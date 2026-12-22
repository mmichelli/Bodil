using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Animation;
using Windows.Foundation;

namespace Ekorn;

/// The motion: short, and only to show what happened.  With animation effects turned off in
/// Windows, everything stands still.  An element is always whole before its animation starts,
/// so one that never runs hides nothing.
internal static class Motion
{
    private static readonly Windows.UI.ViewManagement.UISettings system = new();
    public static bool Still => !system.AnimationsEnabled;

    /// Slides in from dx, dy to where it stands.
    public static T SlideIn<T>(T e, double dx, double dy = 0, int ms = 220) where T : FrameworkElement
    {
        if (Still) return e;
        var t = new TranslateTransform();
        e.RenderTransform = t;
        WhenLoaded(e, () => Play(Line(t, "X", dx, 0, ms), Line(t, "Y", dy, 0, ms), Line(e, "Opacity", 0, 1, ms)));
        return e;
    }

    /// Springs up to its size: a step that is done.
    public static T Pop<T>(T e) where T : FrameworkElement
    {
        if (Still) return e;
        var s = new ScaleTransform();
        e.RenderTransform = s;
        e.RenderTransformOrigin = new Point(0.5, 0.5);
        var spring = new BackEase { EasingMode = EasingMode.EaseOut, Amplitude = 0.8 };
        WhenLoaded(e, () => Play(Line(s, "ScaleX", 0.3, 1, 360, spring), Line(s, "ScaleY", 0.3, 1, 360, spring)));
        return e;
    }

    /// The bar glides from where it stood.
    public static ProgressBar Glide(ProgressBar bar, double from)
    {
        if (Still || from == bar.Value) return bar;
        var to = bar.Value;
        WhenLoaded(bar, () =>
        {
            var a = Line(bar, "Value", from, to, 350);
            a.EnableDependentAnimation = true;
            Play(a);
        });
        return bar;
    }

    /// One ring of light around the card: the year is locked.
    public static FrameworkElement Ring(FrameworkElement card)
    {
        if (Still) return card;
        var light = new Border { Style = Ui.St("EkornRing"), Margin = new Thickness(-5), Opacity = 0, IsHitTestVisible = false };
        var g = new Grid();
        g.Children.Add(card);
        g.Children.Add(light);
        WhenLoaded(light, () => Play(Line(light, "Opacity", 0.8, 0, 900)));
        return g;
    }

    private static void WhenLoaded(FrameworkElement e, Action run)
    {
        void Once(object _, RoutedEventArgs __) { e.Loaded -= Once; run(); }
        e.Loaded += Once;
    }

    private static DoubleAnimation Line(DependencyObject target, string property, double from, double to, int ms, EasingFunctionBase? ease = null)
    {
        var a = new DoubleAnimation { From = from, To = to, Duration = new Duration(TimeSpan.FromMilliseconds(ms)), EasingFunction = ease ?? new CubicEase { EasingMode = EasingMode.EaseOut } };
        Storyboard.SetTarget(a, target);
        Storyboard.SetTargetProperty(a, property);
        return a;
    }

    private static void Play(params DoubleAnimation[] lines)
    {
        var s = new Storyboard();
        foreach (var l in lines) s.Children.Add(l);
        s.Begin();
    }
}
