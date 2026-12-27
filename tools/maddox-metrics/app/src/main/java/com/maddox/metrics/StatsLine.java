package com.maddox.metrics;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * One second of Quest performance stats, parsed from the line the runtime writes to the log
 * under the "VrApi" tag, for example:
 *
 * FPS=72/72,Prd=38ms,Tear=0,Early=0,Stale=0,Stale2/5/10/max=0/0/0/0,VSnc=1,Lat=-1,Fov=0,
 * CPU4/GPU=2/2,1171/441MHz,OC=FF,TA=0/0/0,SP=N/N/N,Mem=2092MHz,Free=2975MB,PLS=0,
 * Temp=32.2C/0.0C,TW=1.25ms,App=4.49ms,GD=0.00ms,CPU&GPU=12.96ms,LCnt=2(DR72,LM2),
 * GPU%=0.43,CPU%=0.37(W0.50),DSF=1.00,...
 */
public final class StatsLine {
    /** Every key=value in the line, in order. A value with no key is stored as "previousKey+". */
    public final Map<String, String> values;

    private StatsLine(Map<String, String> values) {
        this.values = values;
    }

    /** Returns null when the line isn't a stats line. */
    public static StatsLine parse(String line) {
        if (line == null) {
            return null;
        }
        int start = line.indexOf("FPS=");
        if (start < 0) {
            return null;
        }

        // Split on commas, but not the ones inside brackets like LCnt=2(DR72,LM2)
        List<String> tokens = new ArrayList<>();
        StringBuilder current = new StringBuilder();
        int depth = 0;
        for (int i = start; i < line.length(); i++) {
            char c = line.charAt(i);
            if (c == '(') {
                depth++;
            } else if (c == ')') {
                depth = Math.max(0, depth - 1);
            }
            if (c == ',' && depth == 0) {
                tokens.add(current.toString());
                current.setLength(0);
            } else {
                current.append(c);
            }
        }
        tokens.add(current.toString());

        Map<String, String> values = new LinkedHashMap<>();
        String lastKey = null;
        for (String raw : tokens) {
            String token = raw.trim();
            if (token.isEmpty()) {
                continue;
            }
            int eq = token.indexOf('=');
            if (eq > 0) {
                lastKey = token.substring(0, eq);
                values.put(lastKey, token.substring(eq + 1));
            } else if (lastKey != null) {
                values.put(lastKey + "+", token);
            }
        }
        // A line that got cut off before the frame rate isn't worth showing
        if (Float.isNaN(number(values.get("FPS"), 0, Float.NaN))) {
            return null;
        }
        return new StatsLine(values);
    }

    public String get(String key) {
        return values.get(key);
    }

    /** Rendered frames per second (the first number of FPS=65/72). */
    public float fps() {
        return number(get("FPS"), 0, Float.NaN);
    }

    /** Display refresh rate (the second number of FPS=65/72), or NaN on old formats. */
    public float refreshRate() {
        String fps = get("FPS");
        if (fps == null || fps.indexOf('/') < 0) {
            return Float.NaN;
        }
        return number(fps, fps.indexOf('/') + 1, Float.NaN);
    }

    /** Prediction time in milliseconds (Prd=38ms). */
    public float predictionMs() {
        return number(get("Prd"), 0, Float.NaN);
    }

    /** GPU busy share, 0-1 (GPU%=0.43). */
    public float gpuUse() {
        return number(get("GPU%"), 0, Float.NaN);
    }

    /** Average CPU busy share, 0-1 (CPU%=0.37(W0.50)). */
    public float cpuUse() {
        return number(get("CPU%"), 0, Float.NaN);
    }

    /** Busiest CPU core share, 0-1 (the W0.50 in CPU%=0.37(W0.50)). */
    public float cpuWorstCore() {
        String cpu = get("CPU%");
        if (cpu == null) {
            return Float.NaN;
        }
        int w = cpu.indexOf("(W");
        return w < 0 ? Float.NaN : number(cpu, w + 2, Float.NaN);
    }

    /** "2/2" from CPU4/GPU=2/2, whatever the measured core number is. */
    public String cpuGpuLevels() {
        String key = levelsKey();
        return key == null ? null : get(key);
    }

    /** "1171/441MHz", the clocks that follow the levels. */
    public String cpuGpuClocks() {
        String key = levelsKey();
        return key == null ? null : get(key + "+");
    }

    private String levelsKey() {
        for (String key : values.keySet()) {
            if (key.startsWith("CPU") && key.endsWith("/GPU")) {
                return key;
            }
        }
        return null;
    }

    /** First temperature in Temp=32.2C/0.0C. */
    public float temperatureC() {
        return number(get("Temp"), 0, Float.NaN);
    }

    public float appGpuMs() {
        return number(get("App"), 0, Float.NaN);
    }

    public float frameMs() {
        return number(get("CPU&GPU"), 0, Float.NaN);
    }

    public float compositorMs() {
        return number(get("TW"), 0, Float.NaN);
    }

    public float staleFrames() {
        return number(get("Stale"), 0, Float.NaN);
    }

    public float tears() {
        return number(get("Tear"), 0, Float.NaN);
    }

    public float freeMemoryMb() {
        return number(get("Free"), 0, Float.NaN);
    }

    public String foveation() {
        return get("Fov");
    }

    public String swapInterval() {
        return get("VSnc");
    }

    public float layers() {
        return number(get("LCnt"), 0, Float.NaN);
    }

    /** Reads the number that starts at {@code from}, e.g. "38" from "38ms". */
    static float number(String text, int from, float fallback) {
        if (text == null || from >= text.length()) {
            return fallback;
        }
        int end = from;
        if (end < text.length() && (text.charAt(end) == '-' || text.charAt(end) == '+')) {
            end++;
        }
        boolean digits = false;
        while (end < text.length()) {
            char c = text.charAt(end);
            if (Character.isDigit(c)) {
                digits = true;
            } else if (c != '.') {
                break;
            }
            end++;
        }
        if (!digits) {
            return fallback;
        }
        try {
            return Float.parseFloat(text.substring(from, end));
        } catch (NumberFormatException e) {
            return fallback;
        }
    }
}
