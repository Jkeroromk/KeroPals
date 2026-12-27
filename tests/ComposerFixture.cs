// CI-only desktop fixture. The job compiles this under a test directory with
// one of the allowed host filenames. It is never included in the installer.
using System;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Threading;
using System.Windows.Automation;
using System.Diagnostics.CodeAnalysis;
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
        }catch(Exception ex){Console.WriteLine(ex.GetType().Name);}
    }
    static bool HasLayer(int app, TextBox box) {
        Rect input;
        if(!GetWindowRect(box.Handle,out input))return false;
        bool found=false;
        EnumWindows(delegate(IntPtr w,IntPtr _){
            int id;
            GetWindowThreadProcessId(w,out id);
            Rect r;
            if(id==app && GetWindowRect(w,out r) && r.Right>r.Left+100)
                Console.WriteLine("Surface {0} rect {1},{2}..{3},{4}",IsWindowVisible(w),r.Left,r.Top,r.Right,r.Bottom);
            if(id==app && IsWindowVisible(w) && GetWindowRect(w,out r)
                && r.Left<=input.Left && r.Right>=input.Right && r.Top<=input.Top && r.Bottom>=input.Bottom
                && r.Bottom-r.Top<280 && r.Right-r.Left<850)found=true;
            return !found;
        },IntPtr.Zero);
        return found;
    }
    static void Pump(int ms){
        var timer=Stopwatch.StartNew();
        while(timer.ElapsedMilliseconds<ms){Application.DoEvents();Thread.Sleep(10);}
    }
    static void Type(Form form,TextBox box) {
        if(GetForegroundWindow()!=form.Handle || !box.Focused)throw new Exception("Fixture lacks focus");
        SendKeys.SendWait("x");
        Pump(145);
        var last=new LastInput{Size=8};GetLastInputInfo(ref last);
        Console.WriteLine("Input age {0}ms, automatic events {1}, fixture length {2}",Environment.TickCount-last.Time,updates,box.TextLength);
        if(GetForegroundWindow()!=form.Handle || !box.Focused)throw new Exception("Overlay stole focus");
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
                var editor=new TextBox{Left=70,Top=340,Width=600,Height=64,Multiline=true};
                var other=new TextBox{Left=70,Top=40,Width=600};
                form.Controls.Add(editor);form.Controls.Add(other);
                form.Show();form.Activate();SetForegroundWindow(form.Handle);editor.Focus();
                Pump(700);
                new Thread(Probe){IsBackground=true}.Start();
                Pump(850);
                if(HasLayer(app.Id,editor))throw new Exception("Effect before editing");
                bool seen=false;
                for(int i=0;i<5;i++){
                    Type(form,editor);
                    seen|=HasLayer(app.Id,editor);
                }
                if(!seen)throw new Exception("No caret layer over the focused mock composer");
                Pump(750);
                if(HasLayer(app.Id,editor))throw new Exception("Effect did not expire");
                other.Focus();Pump(300);Type(form,other);
                if(HasLayer(app.Id,other)||HasLayer(app.Id,editor))throw new Exception("Non-composer activation");
                Console.WriteLine("Windows UIA fixture passed: live typing, click-through focus, expiry, unrelated field");
                return 0;
            }finally{
                if(!app.HasExited){app.Kill();app.WaitForExit();}
            }
        }
    }
}
