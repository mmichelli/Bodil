using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;

namespace Ekorn;

public partial class App : Application
{
    private Window? window;

    public App()
    {
        InitializeComponent();
        UnhandledException += (_, e) => Note(e.Exception);
    }

    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        try
        {
            // The helper starts first: its first state says which colours to wear, and WinUI
            // reads the accent as the first window is made.
            var core = new Core(DispatcherQueue.GetForCurrentThread());
            Theme.Wear(this, core.Handshake()?["utseende"]);
            window = new MainWindow(core);
            window.Activate();
        }
        catch (System.Exception e) { Note(e); throw; }
    }

    /// What went wrong, in a file the owner can send: %LOCALAPPDATA%\Ekorn\crash.txt
    public static void Note(System.Exception e)
    {
        try
        {
            var dir = System.IO.Path.Combine(System.Environment.GetFolderPath(System.Environment.SpecialFolder.LocalApplicationData), "Ekorn");
            System.IO.Directory.CreateDirectory(dir);
            System.IO.File.AppendAllText(System.IO.Path.Combine(dir, "crash.txt"), $"{System.DateTime.Now:s}\n{e}\n\n");
        }
        catch (System.Exception) { }
    }
}
