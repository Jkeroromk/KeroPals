// Optional local integration benchmark, built under the test directory only.
// A synthetic Chromium-style top level with a local WebView2 editor. No network,
// no real client changes, no typing or reading input. Keep Kero in its tray.
using System;
using Microsoft.Web.WebView2.Core;
using System.Drawing;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
using System.Threading.Tasks;
using System.Windows.Forms;
using System.Windows.Automation;

class DesktopFixture {
    delegate IntPtr Proc(IntPtr hwnd,uint msg,IntPtr wp,IntPtr lp);
    delegate bool Visitor(IntPtr hwnd,IntPtr p);
    [StructLayout(LayoutKind.Sequential,CharSet=CharSet.Unicode)]
    struct Class {
        public uint style; public Proc callback;
        public int classExtra,windowExtra;
        public IntPtr instance,icon,cursor,background;
        public string menu,name;
    }
    [StructLayout(LayoutKind.Sequential)] struct Rect {
        public int l,t,r,b;
        public int Width {get {return r-l;}}
        public int Height {get {return b-t;}}
        public override string ToString(){return string.Format("{0},{1} {2}x{3}",l,t,Width,Height);}
    }
    [DllImport("user32",CharSet=CharSet.Unicode)] static extern ushort RegisterClass(ref Class wc);
    [DllImport("user32",CharSet=CharSet.Unicode)] static extern IntPtr DefWindowProc(IntPtr hwnd,uint msg,IntPtr wp,IntPtr lp);
    [DllImport("user32",CharSet=CharSet.Unicode)] static extern IntPtr CreateWindowEx(int ex,string cls,string text,uint style,int x,int y,int w,int h,IntPtr parent,IntPtr menu,IntPtr instance,IntPtr data);
    [DllImport("user32",CharSet=CharSet.Unicode)] static extern int GetWindowText(IntPtr hwnd,StringBuilder text,int length);
    [DllImport("user32")] static extern bool GetWindowRect(IntPtr hwnd,out Rect r);
    [DllImport("user32")] static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32")] static extern bool EnumWindows(Visitor fn,IntPtr p);
    [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr hwnd,out int pid);
    [DllImport("user32")] static extern bool MoveWindow(IntPtr hwnd,int x,int y,int w,int h,bool repaint);
    [DllImport("user32")] static extern bool SetForegroundWindow(IntPtr hwnd);
    [DllImport("user32")] static extern IntPtr GetForegroundWindow();
    [DllImport("user32")] static extern bool SetProcessDPIAware();
    [DllImport("user32")] static extern bool DestroyWindow(IntPtr hwnd);
    [DllImport("user32")] static extern int GetWindowLong(IntPtr hwnd,int index);
    [DllImport("user32")] static extern IntPtr WindowFromPoint(Point point);
    [DllImport("user32")] static extern IntPtr GetAncestor(IntPtr hwnd,uint flags);
    static Proc callback=DefWindowProc;
    static IntPtr host,instance=Marshal.GetHINSTANCE(typeof(DesktopFixture).Module);
    static CoreWebView2Controller controller;
    static int app;
    static Process[] processes;
    static T Wait<T>(Task<T> work){
        var sw=Stopwatch.StartNew();
        while(!work.IsCompleted && sw.ElapsedMilliseconds<20000)Pump(15);
        if(!work.IsCompleted)throw new Exception("WebView2 fixture timeout");
        return work.GetAwaiter().GetResult();
    }
    static void Describe(){
        Wait(Task.Run(delegate(){
            var root=AutomationElement.FromHandle(host);
            var edits=root.FindAll(TreeScope.Descendants,new PropertyCondition(AutomationElement.ControlTypeProperty,ControlType.Edit));
            foreach(AutomationElement el in edits)Console.WriteLine("Editor {0} focus={1}",el.Current.BoundingRectangle,el.Current.HasKeyboardFocus);
            var buttons=root.FindAll(TreeScope.Descendants,new PropertyCondition(AutomationElement.ControlTypeProperty,ControlType.Button));
            foreach(AutomationElement b in buttons)Console.WriteLine("Fixture button {0} {1}",b.Current.Name,b.Current.BoundingRectangle);
            return true;
        }));
    }
    static void Pump(int ms){
        var sw=Stopwatch.StartNew();
        do{ Application.DoEvents();Thread.Sleep(6); }while(sw.ElapsedMilliseconds<ms);
        if(!IsWindowVisible(host))throw new Exception("Test window closed");
    }
    static Rect Window(string title){
        var result=new Rect();
        EnumWindows(delegate(IntPtr w,IntPtr p){
            int id; GetWindowThreadProcessId(w,out id);
            if(id!=app)return true;
            var text=new StringBuilder(100);
            GetWindowText(w,text,100);
            if(title==null){
                Rect r;GetWindowRect(w,out r);
                if(text.ToString().Contains("Kero"))Console.WriteLine("{0} {1} visible={2}",text,r,IsWindowVisible(w));
                return true;
            }
            if(!IsWindowVisible(w))return true;
            if(text.ToString()!=title)return true;
            if(title.Contains("Claude") && (GetWindowLong(w,-20)&32)==0)
                Console.WriteLine("Warning: wallpaper has no WS_EX_TRANSPARENT");
            GetWindowRect(w,out result);
            return false;
        },IntPtr.Zero);
        return result;
    }
    static Rect Pet(){return Window("Kero Pals");}
    static Rect Wall(){return Window("Kero Pals · Claude 聊天背景");}
    static void CheckHits(){
        var pet=Pet();
        if(pet.Width<1)throw new Exception("Companion not visible");
        var face=WindowFromPoint(new Point(pet.l+pet.Width/2,pet.t+pet.Height/2));
        int pid;GetWindowThreadProcessId(face,out pid);
        if(pid!=app)throw new Exception("Companion missing or not clickable");
        var empty=WindowFromPoint(new Point(pet.l+pet.Width/2,pet.b-3));
        if(GetAncestor(empty,2)!=host)throw new Exception("Transparent edge blocked the composer");
        Console.WriteLine("Visible pixels accept interaction and composer edge passes through");
    }
    static double CPU(out long memory){
        double cpu=0;memory=0;
        foreach(var p in processes){p.Refresh();cpu+=p.TotalProcessorTime.TotalSeconds;memory+=p.PrivateMemorySize64;}
        return cpu;
    }
    static void Measure(string state,int seconds){
        long mem;
        var before=CPU(out mem);
        var native=processes[0].TotalProcessorTime.TotalSeconds;
        var sw=Stopwatch.StartNew();
        int count=0,fixedCount=0;
        var anchor=Pet();
        if(anchor.Width==0 || Wall().Width==0)throw new Exception("No matching Kero overlays");
        while(sw.ElapsedMilliseconds<seconds*1000){
            Pump(100);
            if(GetForegroundWindow()!=host)throw new Exception("Fixture lost foreground");
            if(Pet().Equals(anchor))fixedCount++;
            count++;
        }
        double elapsed=sw.Elapsed.TotalSeconds;
        var rust=(processes[0].TotalProcessorTime.TotalSeconds-native)/elapsed;
        var usage=(CPU(out mem)-before)/elapsed;
        Console.WriteLine("Windows host {0:F2}%, WebView2 {1:F2}%",100*rust/Environment.ProcessorCount,100*(usage-rust)/Environment.ProcessorCount);
        Console.WriteLine("{0}: cores={1:F3} CPU={2:F2}% private={3:F1}MiB fixed={4}/{5} pal={6} wall={7}",
            state,usage,100*usage/Environment.ProcessorCount,mem/1048576.0,fixedCount,count,anchor,Wall());
    }
    [STAThread] static int Main(string[] args){
        try{
            SetProcessDPIAware();
            app=int.Parse(args[0]);
            processes=Array.ConvertAll(args,part=>Process.GetProcessById(int.Parse(part)));
            var wc=new Class{callback=callback,instance=instance,background=(IntPtr)7,name="Chrome_WidgetWin_KeroFixture"};
            if(RegisterClass(ref wc)==0)throw new Exception("Class registration");
            host=CreateWindowEx(0,wc.name,"Local Kero Pals rendering benchmark",0x90000000,90,92,1060,680,
                IntPtr.Zero,IntPtr.Zero,instance,IntPtr.Zero);
            var env=Wait(CoreWebView2Environment.CreateAsync());
            controller=Wait(env.CreateCoreWebView2ControllerAsync(host));
            controller.Bounds=new Rectangle(0,0,1060,680);
            using(var g=Graphics.FromHwnd(host))controller.ZoomFactor=96.0/g.DpiX;
            controller.IsVisible=true;
            var page=controller.CoreWebView2;
            page.NavigateToString(@"<!doctype html><style>body{margin:30px;background:#222334;color:white;font:18px Segoe UI}
                main{position:absolute;left:84px;top:512px;width:888px;height:138px;background:#383849;border-radius:20px}
                #prompt-textarea{position:absolute;left:18px;top:22px;width:795px;height:76px}button{position:absolute;left:818px;top:50px;width:60px;height:38px}
                #banner{display:none;width:100%;height:41px}
                #timer{margin:auto;width:160px;height:25px;white-space:nowrap;border-radius:12px;background:#17172b;text-align:center}
                main.working{top:403px!important;height:179px}
                .working #banner{display:block}.working #prompt-textarea{top:63px}.working button{top:91px}</style>
                Kero Pals &nbsp; / &nbsp; Local rendering test &nbsp; • &nbsp; No messages will be sent
                <main id='panel'><div role='group' id='banner' class='relative px-[var(--home-composer-inline-inset)] electron:grid'>
                <div role='group' id='timer' class='flex items-center whitespace-nowrap select-none'>∞ Working 11m 39s</div></div>
                <div role='textbox' class='ProseMirror' id='prompt-textarea' contenteditable='true'></div><button id='command'>Send</button></main>");
            Pump(800);
            SetForegroundWindow(host);controller.MoveFocus(CoreWebView2MoveFocusReason.Programmatic);
            page.ExecuteScriptAsync("document.getElementById('prompt-textarea').focus()");Pump(1000);
            Describe();Pump(4000);
            Window(null);
            Console.WriteLine("Overlays: pet={0} wall={1} foreground={2}",Pet(),Wall(),GetForegroundWindow()==host);
            if(GetAncestor(WindowFromPoint(new Point(390,350)),2)!=host)
                throw new Exception("Wallpaper blocked pointer input or fixture is covered");
            CheckHits();
            Measure("idle",12);
            Wait(page.ExecuteScriptAsync("document.getElementById('command').innerText='Stop'"));Pump(2500);
            Describe();
            Measure("generating",12);
            CheckHits();
            page.ExecuteScriptAsync("document.getElementById('command').innerText='Send'");Pump(1900);
            Rect p=Pet(),wall=Wall();
            int missing=0;
            for(int i=1;i<=32;i++){
                MoveWindow(host,90+3*i,92+2*i,1060,680,true);
                controller.NotifyParentWindowPositionChanged();
                Pump(20);
                if(Wall().Width==0 || Pet().Width==0)missing++;
            }
            Pump(460);
            if(missing!=0 || Math.Abs(Pet().l-p.l-96)>2 || Math.Abs(Pet().t-p.t-64)>2 ||
                Wall().l-wall.l!=96 || Wall().t-wall.t!=64)throw new Exception("Motion mismatch or disappearance");
            p=Pet();
            Console.WriteLine(Wait(page.ExecuteScriptAsync("document.getElementById('panel').style.top='444px'")));
            var sw=Stopwatch.StartNew();
            while(sw.ElapsedMilliseconds<4000 && Math.Abs(Pet().t-p.t+68)>2)Pump(20);
            Console.WriteLine("Retarget {0} ms. Before {1}, after {2}",sw.ElapsedMilliseconds,p,Pet());
            Describe();
            if(Math.Abs(Pet().t-p.t+68)>2)throw new Exception("No editor retarget");
            Console.WriteLine("Motion and editor geometry passed");
            var home=Pet();
            Wait(page.ExecuteScriptAsync("document.getElementById('panel').className='working'"));
            Pump(2000);
            var shifted=Pet();
            Console.WriteLine("Persistent badge: home={0}, shifted={1}",home,shifted);
            var left=Wall().l+84+(888-160)/2;
            if(shifted.Width==0 || Math.Abs(shifted.t-home.t)>2 ||
                (shifted.r>left-10 && shifted.l<left+170))throw new Exception("Working badge overlap");
            var chipCenter=new Point(left+80,Wall().t+415);
            if(GetAncestor(WindowFromPoint(chipCenter),2)!=host)
                throw new Exception("Working badge blocked");
            Wait(page.ExecuteScriptAsync("document.getElementById('timer').style.width='168px'"));
            // Include the accessibility cache revalidation pass.
            Pump(5600);
            if(Math.Abs(Pet().l-shifted.l)>2)throw new Exception("Timer width shook the anchor");
            Wait(page.ExecuteScriptAsync("document.getElementById('panel').style.left='146px'"));
            Pump(1450);
            if(Math.Abs(Pet().l-shifted.l-62)>2 || Math.Abs(Pet().t-home.t)>2)
                throw new Exception("Working badge drift after sidebar change");
            Wait(page.ExecuteScriptAsync("document.getElementById('panel').style.left='84px';document.getElementById('panel').className=''"));
            Pump(1850);
            if(Math.Abs(Pet().l-home.l)>2 || Math.Abs(Pet().t-home.t)>2)throw new Exception("Dock not restored");
            Console.WriteLine("Working badge clearance, stable timer, dock restoration passed");
            return 0;
        }catch(Exception e){Console.WriteLine(e.Message);return 1;}
        finally{if(controller!=null)controller.Close();if(host!=IntPtr.Zero)DestroyWindow(host);}
    }
}
