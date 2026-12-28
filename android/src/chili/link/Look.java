package chili.link;

import android.content.Context;
import android.graphics.Color;
import android.graphics.Typeface;
import android.graphics.drawable.Drawable;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.RippleDrawable;
import android.content.res.ColorStateList;
import android.text.TextUtils;
import android.view.Gravity;
import android.view.View;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.TextView;

/** The look of the shell: its fonts, thin lines, and the colours of the wallpaper of this phone. */
final class Look {
    /** What every page keeps free at its sides, and what lies between two parts of it. */
    static final int SIDE = 18;
    static final int GAP = 20;
    /** The same between things of one kind, and the height of the head of a page. */
    static final int NEAR = 10;
    static final int HEAD = 46;

    final int surface;
    final int plate;
    final int edge;
    final int text;
    final int dull;
    /** Between the ground and what is dull. */
    final int low;
    /** Hands and marks that point at something. */
    final int hot = Color.rgb(255, 104, 84);
    final int accent;
    /** Every kind of plan has its own colour, the same with any wallpaper: it is known before it is read. */
    final int sky = Color.rgb(122, 184, 255);
    final int rose = Color.rgb(255, 134, 184);
    final int mint = Color.rgb(118, 226, 160);
    final int sun = Color.rgb(255, 190, 92);
    final int error = Color.rgb(255, 110, 100);

    private static Typeface mono;
    private static Typeface icons;

    private final Context context;
    private final float density;

    Look(Context context) {
        this.context = context;
        density = context.getResources().getDisplayMetrics().density;
        surface = context.getColor(android.R.color.system_neutral1_1000);
        plate = context.getColor(android.R.color.system_neutral1_900);
        edge = context.getColor(android.R.color.system_neutral2_700);
        text = context.getColor(android.R.color.system_neutral1_50);
        dull = context.getColor(android.R.color.system_neutral2_400);
        accent = context.getColor(android.R.color.system_accent1_200);
        low = Live.mix(surface, dull, 0.38f);
        if (mono == null) {
            mono = Typeface.createFromAsset(context.getAssets(), "ChiliMono.ttf");
            icons = Typeface.createFromAsset(context.getAssets(), "ChiliIcons.ttf");
        }
    }

    Typeface mono() {
        return mono;
    }

    Typeface icons() {
        return icons;
    }

    /** The colour of what a plan is. */
    int tone(Plan plan) {
        return tone(plan.kind);
    }

    int tone(String kind) {
        return switch (kind) {
            case Plan.BIRTHDAY -> rose;
            case Plan.TODO -> mint;
            case Plan.SHIFTS -> sun;
            default -> sky;
        };
    }

    /** A plate in a colour, so faint that words are read on it. */
    Drawable tinted(int tone) {
        GradientDrawable box = box(Live.mix(surface, tone, 0.16f), Live.mix(surface, tone, 0.42f));
        box.setCornerRadius(dp(14));
        return box;
    }

    /** The light of an hour, by its part of the day: a blue night, a rosy morning, a golden noon and a violet evening. */
    int light(float at) {
        int[] tones = {Color.rgb(70, 84, 190), Color.rgb(236, 120, 150), Color.rgb(246, 190, 96), Color.rgb(160, 104, 226)};
        float part = at * 4 % 4;
        int from = (int) part;
        return Live.mix(tones[from], tones[(from + 1) % 4], part - from);
    }

    int dp(float size) {
        return Math.round(size * density);
    }

    GradientDrawable box(int fill, int line) {
        GradientDrawable box = new GradientDrawable();
        box.setColor(fill);
        box.setCornerRadius(dp(9));
        box.setStroke(Math.max(1, dp(1)), line);
        return box;
    }

    /** What is read lies on a plain plate. */
    Drawable plate() {
        GradientDrawable box = box(plate, Live.mix(plate, edge, 0.6f));
        box.setCornerRadius(dp(14));
        return box;
    }

    /** What is touched has the dots of the shell. */
    Drawable clouds() {
        return new Plate(this);
    }

    /** What the pages lie on. */
    Drawable ground() {
        return new android.graphics.drawable.ColorDrawable(surface);
    }

    /** What lies here gives way under the finger. Made here, as a new sort of resources would give other numbers to the old ones, and the icon of a notification is known by its number over an update. */
    <T extends View> T sinks(T view) {
        android.animation.StateListAnimator all = new android.animation.StateListAnimator();
        all.addState(new int[] {android.R.attr.state_pressed}, scale(0.965f, 70));
        all.addState(new int[0], scale(1, 280));
        view.setStateListAnimator(all);
        return view;
    }

    private static android.animation.Animator scale(float to, long time) {
        android.animation.ObjectAnimator both = android.animation.ObjectAnimator.ofPropertyValuesHolder((Object) null,
            android.animation.PropertyValuesHolder.ofFloat(View.SCALE_X, to), android.animation.PropertyValuesHolder.ofFloat(View.SCALE_Y, to));
        both.setDuration(time);
        if (to == 1) {
            both.setInterpolator(new android.view.animation.OvershootInterpolator(2.4f));
        }
        return both;
    }

    Drawable touched(Drawable under) {
        return new RippleDrawable(ColorStateList.valueOf(accent & 0x40ffffff), under, box(Color.WHITE, Color.WHITE));
    }

    TextView words(String words, float size, int colour) {
        TextView view = new TextView(context);
        view.setTypeface(mono);
        view.setTextSize(size);
        view.setTextColor(colour);
        view.setText(words);
        return view;
    }

    TextView line(String words, float size, int colour) {
        TextView view = words(words, size, colour);
        view.setSingleLine(true);
        view.setEllipsize(TextUtils.TruncateAt.END);
        return view;
    }

    /** The font turns the name of an icon into it. */
    TextView icon(String name, float size, int colour) {
        TextView view = new TextView(context);
        view.setTypeface(icons);
        view.setTextSize(size);
        view.setTextColor(colour);
        view.setText(name);
        view.setGravity(Gravity.CENTER);
        view.setIncludeFontPadding(false);
        view.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO);
        return view;
    }

    /** Icons and boxes of lines under each other stand in one column. */
    android.widget.FrameLayout cell(View inside) {
        android.widget.FrameLayout cell = new android.widget.FrameLayout(context);
        cell.addView(inside, new android.widget.FrameLayout.LayoutParams(android.widget.FrameLayout.LayoutParams.WRAP_CONTENT, android.widget.FrameLayout.LayoutParams.WRAP_CONTENT, Gravity.CENTER));
        cell.setLayoutParams(sized(28, 48));
        return cell;
    }

    /** A line to write in. */
    EditText field(String hint) {
        EditText field = new EditText(context);
        field.setTypeface(mono);
        field.setTextSize(15);
        field.setTextColor(text);
        field.setHint(hint);
        field.setHintTextColor(dull);
        field.setBackground(box(surface, edge));
        field.setPadding(dp(12), dp(8), dp(12), dp(8));
        field.setMinHeight(dp(50));
        return field;
    }

    LinearLayout row(View... views) {
        LinearLayout row = new LinearLayout(context);
        row.setGravity(Gravity.CENTER_VERTICAL);
        for (View view : views) {
            row.addView(view);
        }
        return row;
    }

    /** Views of the same width side by side. */
    LinearLayout even(View... views) {
        LinearLayout row = new LinearLayout(context);
        for (View view : views) {
            LinearLayout.LayoutParams place = new LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1);
            place.leftMargin = row.getChildCount() == 0 ? 0 : dp(8);
            row.addView(view, place);
        }
        return row;
    }

    LinearLayout column() {
        LinearLayout column = new LinearLayout(context);
        column.setOrientation(LinearLayout.VERTICAL);
        return column;
    }

    LinearLayout.LayoutParams wide(float above) {
        LinearLayout.LayoutParams place = new LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        place.topMargin = dp(above);
        return place;
    }

    LinearLayout.LayoutParams sized(float wide, float tall) {
        return new LinearLayout.LayoutParams(dp(wide), dp(tall));
    }

    static LinearLayout.LayoutParams rest() {
        return new LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1);
    }
}
