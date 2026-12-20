package com.maddox.predictionstest;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.RectF;
import android.view.MotionEvent;
import android.view.View;

/**
 * Predictions working inside this app: move the controller pointer over the box and a teal dot
 * runs ahead of it by (pointer speed x prediction time), the same maths as Maddox Link's
 * Prediction slider.
 */
public class PredictionPad extends View {
    private static final float SMOOTHING = 0.5f;
    private static final long STOPPED_AFTER_MS = 100;

    private final Paint background = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint pointer = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint predicted = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint link = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint hint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final RectF bounds = new RectF();
    private final float density;

    private int predictionMs;
    private boolean hasPointer;
    private float x, y;
    private float velocityX, velocityY; // pixels per millisecond
    private long lastEventTime;

    public PredictionPad(Context context) {
        super(context);
        density = context.getResources().getDisplayMetrics().density;
        background.setColor(Color.rgb(0x1C, 0x22, 0x28));
        pointer.setColor(Color.WHITE);
        predicted.setColor(Color.rgb(0x46, 0xDE, 0xC6));
        link.setColor(Color.rgb(0x46, 0xDE, 0xC6));
        link.setStrokeWidth(3 * density);
        hint.setColor(Color.rgb(0x9A, 0xA4, 0xAE));
        hint.setTextSize(15 * density);
        hint.setTextAlign(Paint.Align.CENTER);
    }

    public void setPredictionMs(int ms) {
        predictionMs = ms;
        invalidate();
    }

    @Override
    public boolean onHoverEvent(MotionEvent event) {
        track(event);
        return true;
    }

    @Override
    public boolean onTouchEvent(MotionEvent event) {
        track(event);
        return true;
    }

    private void track(MotionEvent event) {
        int action = event.getActionMasked();
        if (action == MotionEvent.ACTION_HOVER_EXIT || action == MotionEvent.ACTION_CANCEL) {
            hasPointer = false;
            invalidate();
            return;
        }
        long time = event.getEventTime();
        float newX = event.getX();
        float newY = event.getY();
        if (hasPointer) {
            long dt = time - lastEventTime;
            if (dt > 0 && dt < STOPPED_AFTER_MS) {
                float vx = (newX - x) / dt;
                float vy = (newY - y) / dt;
                velocityX += (vx - velocityX) * SMOOTHING;
                velocityY += (vy - velocityY) * SMOOTHING;
            } else if (dt >= STOPPED_AFTER_MS) {
                velocityX = 0;
                velocityY = 0;
            }
        }
        x = newX;
        y = newY;
        lastEventTime = time;
        hasPointer = true;
        invalidate();
    }

    @Override
    protected void onDraw(Canvas canvas) {
        float corner = 16 * density;
        bounds.set(0, 0, getWidth(), getHeight());
        canvas.drawRoundRect(bounds, corner, corner, background);

        if (!hasPointer) {
            canvas.drawText("Point your controller here and move it", getWidth() / 2f,
                    getHeight() / 2f, hint);
            return;
        }

        boolean moving = android.os.SystemClock.uptimeMillis() - lastEventTime < STOPPED_AFTER_MS;
        float leadX = moving ? velocityX * predictionMs : 0;
        float leadY = moving ? velocityY * predictionMs : 0;
        float px = x + leadX;
        float py = y + leadY;

        canvas.drawLine(x, y, px, py, link);
        canvas.drawCircle(x, y, 8 * density, pointer);
        canvas.drawCircle(px, py, 12 * density, predicted);
        canvas.drawText("white = your pointer, teal = with " + predictionMs + " ms prediction",
                getWidth() / 2f, getHeight() - 14 * density, hint);

        if (moving) {
            // keep redrawing so the teal dot settles back once you stop
            postInvalidateDelayed(16);
        }
    }
}
