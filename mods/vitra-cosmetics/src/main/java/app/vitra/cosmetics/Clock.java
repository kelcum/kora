package app.vitra.cosmetics;

public final class Clock {
    public static final long SAME_FRAME_NS = 1_500_000L;

    private Clock() {}

    public static long now() {
        return System.nanoTime();
    }

    public static boolean sameFrame(long now, long last) {
        return last != Long.MIN_VALUE && now - last < SAME_FRAME_NS;
    }
}
