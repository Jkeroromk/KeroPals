// CI-only desktop fixture. The job compiles this under a test directory with
// one of the allowed host filenames. It is never included in the installer.
using System;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Threading;
using System.Windows.Automation;
using Microsoft.Web.WebView2.WinForms;
using System.Windows.Forms;

internal static class ComposerFixture {
    [StructLayout(LayoutKind.Sequential)] struct Rect { public int Left,Top,Right,Bottom; }
    delegate bool Visitor(IntPtr window, IntPtr data);
    [DllImport("user32")] static extern bool EnumWindows(Visitor visit, IntPtr data);
    [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr window, out int pid);
    [DllImport("user32")] static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32")] static extern bool GetWindowRect(IntPtr window, out Rect rect);
    [DllImport("user32")] static extern IntPtr GetForegroundWindow();
    [DllImport("user32")] static extern bool SetForegroundWindow(IntPtr window);
    [DllImport("user32")] static extern bool SetProcessDPIAware();

    [StructLayout(LayoutKind.Sequential)] struct LastInput { public int Size, Time; }
    [DllImport("user32")] static extern bool GetLastInputInfo(ref LastInput input);
    static int updates;
    static void Probe() {
        try{
            AutomationElement el=AutomationElement.FocusedElement;
            var data=el.Current;
            Console.WriteLine("Focus class {0} / {1} bounds {2} password {3} focus {4} offscreen {5}",data.ClassName,data.ControlType.ProgrammaticName,data.BoundingRectangle,data.IsPassword,data.HasKeyboardFocus,data.IsOffscreen);
            Automation.AddAutomationEventHandler(TextPattern.TextChangedEvent,el,TreeScope.Element,delegate(object obj,AutomationEventArgs e){Interlocked.Increment(ref updates);});
            Thread.Sleep(5000);
        }catch(Exception ex){Console.WriteLine(ex.GetType().Name);}
    }
    static bool HasLayer(int app) {
        bool found=false;
        EnumWindows(delegate(IntPtr w,IntPtr _){
            int id;
            GetWindowThreadProcessId(w,out id);
            Rect r;
            if(id==app && IsWindowVisible(w) && GetWindowRect(w,out r) &&
                r.Bottom-r.Top<280 && r.Right-r.Left>500 && r.Right-r.Left<850) {
                Console.WriteLine("Surface {0},{1}..{2},{3}",r.Left,r.Top,r.Right,r.Bottom);
                found=true;
            }
            return !found;
        },IntPtr.Zero);
        return found;
    }
    static void Pump(int ms){
        var timer=Stopwatch.StartNew();
        while(timer.ElapsedMilliseconds<ms){Application.DoEvents();Thread.Sleep(10);}
    }
    static void Type(Form form,WebView2 box) {
        if(GetForegroundWindow()!=form.Handle || !box.ContainsFocus)throw new Exception("Fixture lacks focus");
        SendKeys.SendWait("x");
        Pump(145);
        var last=new LastInput{Size=8};GetLastInputInfo(ref last);
        Console.WriteLine("Input age {0}ms, editor events {1}",Environment.TickCount-last.Time,updates);
        if(GetForegroundWindow()!=form.Handle || !box.ContainsFocus)throw new Exception("Overlay stole focus");
    }
    [STAThread] static int Main(string[] args) {
        SetProcessDPIAware();
        using(var app=Process.Start(args[0]))
        using(var form=new Form()){
            try{
                Pump(8500);
                if(app.HasExited)throw new Exception("Desktop app stopped");
                form.Text="Local UIA test fixture";
                form.SetBounds(60,60,760,500);
                form.StartPosition=FormStartPosition.Manual;
                var editor=new WebView2{Dock=DockStyle.Fill};
                form.Controls.Add(editor);
                form.Show();
                var ready=editor.EnsureCoreWebView2Async();
                for(int i=0;i<160 && !ready.IsCompleted;i++)Pump(100);
                if(!ready.IsCompleted)throw new Exception("WebView2 startup timeout");
                ready.GetAwaiter().GetResult();
                editor.NavigateToString(@"<!doctype html><body style='margin:0'>
                    <input id='search' type='search' style='position:absolute;left:70px;top:40px;width:600px;height:40px'>
                    <div id='prompt-textarea' class='ProseMirror' contenteditable='true' role='textbox' aria-multiline='true'
                        style='position:absolute;top:340px;left:70px;width:600px;height:64px;background:#eeeeff;font:18px Arial'></div>");
                Pump(700);
                form.Activate();SetForegroundWindow(form.Handle);editor.Focus();
                editor.CoreWebView2.ExecuteScriptAsync("document.getElementById('prompt-textarea').focus()");
                Pump(900);
                new Thread(Probe){IsBackground=true}.Start();
                Pump(850);
                if(HasLayer(app.Id))throw new Exception("Effect before editing");
                bool seen=false;
                for(int i=0;i<5;i++){
                    Type(form,editor);
                    seen|=HasLayer(app.Id);
                }
                if(!seen)throw new Exception("No caret layer over the focused mock composer");
                Pump(750);
                if(HasLayer(app.Id))throw new Exception("Effect did not expire");
                editor.CoreWebView2.ExecuteScriptAsync("document.getElementById('search').focus()");Pump(450);Type(form,editor);
                if(HasLayer(app.Id))throw new Exception("Non-composer activation");
                Console.WriteLine("Windows UIA fixture passed: live typing, click-through focus, expiry, unrelated field");
                return 0;
            }finally{
                if(!app.HasExited){app.Kill();app.WaitForExit();}
            }
        }
    }
}
