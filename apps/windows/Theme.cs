using System.Text.Json.Nodes;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Media;
using Windows.UI;

namespace Ekorn;

/// The colours the app wears, from `utseende` in the state: Ekorn's own (the website's, the
/// same as crates/core/src/vindu/farger.rs), or the PC's, and the owner's own accent.  Light
/// or dark follows `theme` and is put on the window's content, so it changes at once.  WinUI
/// reads the accent as the first window is made, so a new accent is worn from the next start.
public static class Theme
{
    public static string Worn { get; private set; } = "";

    public static void Wear(Application app, JsonNode? look)
    {
        var colours = look?["colours"]?.GetValue<string>() ?? "ekorn";
        var accent = look?["accent"]?.GetValue<string>() ?? "";
        Worn = colours + accent;
        if (colours != "computer")
        {
            // Light mode draws with the darker shades, dark mode with the lighter ones.
            Accent(app, 0x2F63B0, ("Dark1", 0x2F63B0), ("Dark2", 0x274F8E), ("Dark3", 0x1D3159), ("Light1", 0x6F97D8), ("Light2", 0x8FB1EA), ("Light3", 0xB4CBF2));
            var page = new ResourceDictionary();
            page.ThemeDictionaries["Light"] = Page(page: 0xFFFFFF, card: 0xFFFFFF);
            page.ThemeDictionaries["Default"] = Page(page: 0x1A2030, card: 0x232B3D);
            app.Resources.MergedDictionaries.Add(page);
        }
        if (Hex(accent) is { } own)
        {
            var c = (int)((uint)own.R << 16 | (uint)own.G << 8 | own.B);
            Accent(app, c, ("Dark1", c), ("Dark2", c), ("Dark3", c), ("Light1", c), ("Light2", c), ("Light3", c));
        }
    }

    private static void Accent(Application app, int main, params (string Shade, int Rgb)[] shades)
    {
        app.Resources["SystemAccentColor"] = Rgb(main);
        foreach (var (shade, rgb) in shades) app.Resources["SystemAccentColor" + shade] = Rgb(rgb);
    }

    private static ResourceDictionary Page(int page, int card) => new()
    {
        ["LayerFillColorDefaultBrush"] = new SolidColorBrush(Rgb(page)),
        ["CardBackgroundFillColorDefaultBrush"] = new SolidColorBrush(Rgb(card)),
    };

    public static Color Rgb(int rgb) => Color.FromArgb(255, (byte)(rgb >> 16), (byte)(rgb >> 8), (byte)rgb);

    /// `#rrggbb`, or null for anything else.
    public static Color? Hex(string s) =>
        s.Length == 7 && s[0] == '#' && int.TryParse(s[1..], System.Globalization.NumberStyles.HexNumber, null, out var v) ? Rgb(v) : null;

    /// Light or dark, as the owner chose: `system` follows Windows.
    public static ElementTheme Of(JsonNode? look) => look?["theme"]?.GetValue<string>() switch
    {
        "light" => ElementTheme.Light,
        "dark" => ElementTheme.Dark,
        _ => ElementTheme.Default,
    };
}
