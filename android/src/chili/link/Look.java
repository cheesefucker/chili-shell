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

import java.util.Locale;

/** The look of the shell: its fonts, thin lines, and the colours of the wallpaper of this phone. */
final class Look {
    final int surface;
    final int plate;
    final int edge;
    final int text;
    final int dull;
    final int accent;
    /** Another one, for birthdays. */
    final int warm;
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
        warm = context.getColor(android.R.color.system_accent3_200);
        if (mono == null) {
            mono = Typeface.createFromAsset(context.getAssets(), "ChiliMono.ttf");
            icons = Typeface.createFromAsset(context.getAssets(), "ChiliIcons.ttf");
        }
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

    TextView button(String words, Runnable action) {
        TextView view = line(words.toUpperCase(Locale.ROOT), 13, text);
        view.setGravity(Gravity.CENTER);
        view.setPadding(dp(12), 0, dp(12), 0);
        view.setMinHeight(dp(46));
        view.setBackground(touched(box(surface, edge)));
        view.setOnClickListener(v -> action.run());
        return view;
    }

    TextView key(String icon, String meaning, Runnable action) {
        TextView view = icon(icon, 24, text);
        view.setMinWidth(dp(46));
        view.setMinHeight(dp(46));
        view.setContentDescription(meaning);
        view.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_YES);
        view.setBackground(touched(null));
        view.setOnClickListener(v -> action.run());
        return view;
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
        field.setMinHeight(dp(46));
        return field;
    }

    void burn(TextView button, boolean on) {
        button.setTextColor(on ? surface : text);
        button.setBackground(touched(box(on ? accent : surface, on ? accent : edge)));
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

    static LinearLayout.LayoutParams rest() {
        return new LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1);
    }
}
