// The Windows app draws what Ekorn's core tells it.  The core runs as the helper
// ekorn-tjeneste next to the app, and is spoken to over its standard input and output,
// one JSON object per line (docs/tjeneste.md).  No network port is involved.
using System.Diagnostics;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using Microsoft.UI.Dispatching;

namespace Ekorn;

public sealed class Core
{
    private readonly Process? process;
    private readonly DispatcherQueue ui;
    private readonly Dictionary<int, Action<JsonNode>> waiting = new();
    private int nextId = 1;
    private bool reading, closing;

    /// The whole state from the last reply or event.
    public JsonNode State { get; private set; } = new JsonObject();
    public event Action? Changed;
    /// A job has finished: its name and the event, with ok, result or error.
    public event Action<string, JsonNode>? JobDone;
    /// The helper has stopped by itself.
    public event Action? Gone;

    public Core(DispatcherQueue ui)
    {
        this.ui = ui;
        // Another helper than the one next to the app only in a debug build: in the app that is
        // handed out, an environment variable cannot swap the core that locks and submits.
#if DEBUG
        var exe = Environment.GetEnvironmentVariable("EKORN_TJENESTE") is { Length: > 0 } e ? e : Path.Combine(AppContext.BaseDirectory, "ekorn-tjeneste.exe");
#else
        var exe = Path.Combine(AppContext.BaseDirectory, "ekorn-tjeneste.exe");
#endif
        try
        {
            process = Process.Start(new ProcessStartInfo(exe)
            {
                RedirectStandardInput = true, RedirectStandardOutput = true, UseShellExecute = false, CreateNoWindow = true,
                StandardOutputEncoding = Encoding.UTF8, StandardInputEncoding = new UTF8Encoding(false),
            });
        }
        catch (Exception x) { App.Note(x); process = null; }
    }

    public bool Running => process is not null && !Stopped;
    public bool Stopped { get; private set; }

    /// The first state, read before the window is made.  Null when the helper did not answer.
    public JsonNode? Handshake()
    {
        if (process is null) return null;
        try
        {
            process.StandardInput.WriteLine(new JsonObject { ["id"] = nextId++, ["cmd"] = "state" }.ToJsonString());
            process.StandardInput.Flush();
            var line = process.StandardOutput.ReadLineAsync();
            if (!line.Wait(TimeSpan.FromSeconds(10)) || line.Result is null) return null;
            if (JsonNode.Parse(line.Result) is { } reply && reply["state"] is { } s) State = s.DeepClone();
            return State;
        }
        catch (Exception x) { App.Note(x); return null; }
    }

    /// Starts reading replies and events, on the window's thread.
    public void Start()
    {
        if (process is null || reading) return;
        reading = true;
        var reader = process.StandardOutput;
        Task.Run(async () =>
        {
            while (await reader.ReadLineAsync() is { } line)
            {
                JsonNode? reply;
                try { reply = JsonNode.Parse(line); } catch (JsonException) { continue; }
                if (reply is null) continue;
                ui.TryEnqueue(() => { try { Receive(reply); } catch (Exception e) { App.Note(e); } });
            }
            ui.TryEnqueue(Lost);
        });
    }

    private void Receive(JsonNode reply)
    {
        if (reply["state"] is { } s) State = s.DeepClone();
        if (reply["event"]?.GetValue<string>() == "ferdig") JobDone?.Invoke(reply["jobb"]?.GetValue<string>() ?? "", reply);
        if (reply["id"] is { } idNode && idNode.GetValue<int>() is var id and > 0 && waiting.Remove(id, out var done)) done(reply);
        Changed?.Invoke();
    }

    /// Sends a command.  `then` gets the reply, with the new state already taken in.
    public void Send(string cmd, JsonObject? args = null, Action<JsonNode>? then = null)
    {
        if (process is null || Stopped) return;
        var body = args ?? new JsonObject();
        body["cmd"] = cmd;
        body["id"] = nextId;
        if (then is not null) waiting[nextId] = then;
        nextId++;
        try { process.StandardInput.WriteLine(body.ToJsonString()); process.StandardInput.Flush(); }
        catch (IOException) { Lost(); }
    }

    public Task<JsonNode> Ask(string cmd, JsonObject? args = null)
    {
        var done = new TaskCompletionSource<JsonNode>();
        if (process is null || Stopped) done.SetResult(new JsonObject { ["ok"] = false, ["error"] = "" });
        else Send(cmd, args, r => done.TrySetResult(r));
        return done.Task;
    }

    private void Lost()
    {
        if (Stopped || closing) return;
        Stopped = true;
        Gone?.Invoke();
    }

    /// Closes the helper's input and waits for it: a job that is running, such as a send, is
    /// finished first, so it is never stopped halfway.
    public void Close()
    {
        closing = true;
        try { process?.StandardInput.Close(); process?.WaitForExit(30_000); if (process is { HasExited: false }) process.Kill(); }
        catch (Exception) { }
    }
}
