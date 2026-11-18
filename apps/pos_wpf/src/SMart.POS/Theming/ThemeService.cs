using System.IO;
using System.Text.Json;
using System.Windows;
using System.Windows.Media;
using WpfApplication = System.Windows.Application;

namespace SMart.POS.Theming;

public enum UiThemeMode
{
    Dark,
    Light
}

public sealed record AccentPreset(string Name, Color Primary, Color Secondary);

public static class ThemeService
{
    private const string SettingsFileName = "ui_theme.json";

    public static UiThemeMode Mode { get; private set; } = UiThemeMode.Light;
    public static string AccentName { get; private set; } = "emerald";

    public static IReadOnlyList<AccentPreset> Accents { get; } = new[]
    {
        new AccentPreset("emerald", Color.FromRgb(0x16, 0xA3, 0x4A), Color.FromRgb(0x15, 0x80, 0x3D)),
        new AccentPreset("teal",    Color.FromRgb(0x00, 0xD4, 0xAA), Color.FromRgb(0x00, 0xB4, 0xD8)),
        new AccentPreset("ocean",   Color.FromRgb(0x3B, 0x82, 0xF6), Color.FromRgb(0x60, 0xA5, 0xFA)),
        new AccentPreset("violet",  Color.FromRgb(0x8B, 0x5C, 0xF6), Color.FromRgb(0xC0, 0x84, 0xFC)),
        new AccentPreset("amber",   Color.FromRgb(0xF5, 0x9E, 0x0B), Color.FromRgb(0xFB, 0xBF, 0x24)),
        new AccentPreset("rose",    Color.FromRgb(0xEC, 0x48, 0x99), Color.FromRgb(0xF4, 0x72, 0xB6)),
    };

    public static void ApplySaved()
    {
        try
        {
            var path = Path.Combine(AppContext.BaseDirectory, SettingsFileName);
            if (File.Exists(path))
            {
                using var doc = JsonDocument.Parse(File.ReadAllText(path));
                if (doc.RootElement.TryGetProperty("mode", out var modeEl) && modeEl.GetString() is string mode)
                {
                    Mode = mode.Equals("light", StringComparison.OrdinalIgnoreCase)
                        ? UiThemeMode.Light
                        : UiThemeMode.Dark;
                }

                if (doc.RootElement.TryGetProperty("accent", out var accentEl) && accentEl.GetString() is string accent
                    && Accents.Any(a => a.Name == accent))
                {
                    AccentName = accent!;
                }
            }
        }
        catch
        {
            // Corrupt settings must never block startup.
        }

        // Always apply a concrete theme so the first launch matches the
        // defaults (App.xaml merges DarkTheme statically; without this a fresh
        // install would show dark while Mode reports Light).
        Apply(Mode, AccentName);
    }

    public static void SetMode(UiThemeMode mode) => Apply(mode, AccentName);

    public static void ToggleMode() =>
        SetMode(Mode == UiThemeMode.Dark ? UiThemeMode.Light : UiThemeMode.Dark);

    public static void SetAccent(string name)
    {
        if (Accents.Any(a => a.Name == name))
        {
            Apply(Mode, name);
        }
    }

    public static void Apply(UiThemeMode mode, string accentName)
    {
        Mode = mode;
        AccentName = accentName;

        var app = WpfApplication.Current;
        if (app is null)
        {
            return;
        }

        var source = new Uri(
            $"pack://application:,,,/Themes/{(mode == UiThemeMode.Dark ? "DarkTheme" : "LightTheme")}.xaml");
        var dictionary = new ResourceDictionary { Source = source };

        app.Resources.MergedDictionaries.Clear();
        app.Resources.MergedDictionaries.Add(dictionary);

        ApplyAccent();
        Save();
    }

    private static void ApplyAccent()
    {
        var preset = Accents.First(a => a.Name == AccentName);
        var resources = WpfApplication.Current.Resources;

        resources["AccentPrimary"] =new SolidColorBrush(preset.Primary);
        resources["AccentSecondary"] = new SolidColorBrush(preset.Secondary);
        resources["OnAccent"] = new SolidColorBrush(IsBright(preset.Primary) ? Color.FromRgb(0x0F, 0x11, 0x17) : Colors.White);
        resources["AccentGradient"] = new LinearGradientBrush(preset.Primary, preset.Secondary, 45d);
        resources["AccentTint"] = Tint(preset.Primary, 0x14);
        resources["AccentTintAlt"] = Tint(preset.Secondary, 0x14);
        resources["AccentRing"] = Tint(preset.Primary, 0x33);

        resources["GlowA"] = new RadialGradientBrush(
            Tint(preset.Primary, 0x26).Color,
            Color.FromArgb(0, preset.Primary.R, preset.Primary.G, preset.Primary.B))
        {
            Center = new Point(0.85, 0.1),
            RadiusX = 0.5,
            RadiusY = 0.5,
        };
        resources["GlowB"] = new RadialGradientBrush(
            Tint(preset.Secondary, 0x26).Color,
            Color.FromArgb(0, preset.Secondary.R, preset.Secondary.G, preset.Secondary.B))
        {
            Center = new Point(0.1, 0.9),
            RadiusX = 0.5,
            RadiusY = 0.5,
        };
    }

    private static bool IsBright(Color c)
    {
        var luminance = (0.299 * c.R + 0.587 * c.G + 0.114 * c.B) / 255d;
        return luminance > 0.55;
    }

    private static SolidColorBrush Tint(Color color, byte alpha) =>
        new(Color.FromArgb(alpha, color.R, color.G, color.B));

    private static void Save()
    {
        try
        {
            var path = Path.Combine(AppContext.BaseDirectory, SettingsFileName);
            var state = new { mode = Mode.ToString().ToLowerInvariant(), accent = AccentName };
            File.WriteAllText(path, JsonSerializer.Serialize(state));
        }
        catch
        {
            // Read-only install dir etc. — theme still applies for this session.
        }
    }
}
