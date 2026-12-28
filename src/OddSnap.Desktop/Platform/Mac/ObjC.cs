using System.Collections.Concurrent;
using System.Runtime.InteropServices;

namespace OddSnap.Platform.Mac;

/// <summary>Calls the frameworks of macOS, which speak Objective-C.</summary>
internal static unsafe class ObjC
{
    private const string Runtime = "/usr/lib/libobjc.A.dylib", CoreFoundation = "/System/Library/Frameworks/CoreFoundation.framework/CoreFoundation";
    private static readonly ConcurrentDictionary<string, nint> Selectors = [], Classes = [];

    [StructLayout(LayoutKind.Sequential)]
    public readonly record struct PointD(double X, double Y);

    [StructLayout(LayoutKind.Sequential)]
    public readonly record struct SizeD(double Width, double Height);

    [StructLayout(LayoutKind.Sequential)]
    public readonly record struct Area(double X, double Y, double Width, double Height);

    [StructLayout(LayoutKind.Sequential)]
    public readonly record struct Range(nint Start, nint Length);

    [StructLayout(LayoutKind.Sequential)]
    public readonly record struct Time(long Value, int Scale, uint Flags, long Epoch);

    public static nint Selector(string name) => Selectors.GetOrAdd(name, sel_registerName);

    /// <summary>Loads the framework that has it, when its name is given.</summary>
    public static nint Class(string name, string? framework = null) => Classes.GetOrAdd(name, _ =>
    {
        if (framework is not null)
            NativeLibrary.TryLoad($"/System/Library/Frameworks/{framework}.framework/{framework}", out nint _);
        return objc_getClass(name);
    });

    // One for every shape of call, because each has to be made as a normal function call of that shape.
    public static nint Send(nint target, string selector) => Get(target, Selector(selector));
    public static nint Send(nint target, string selector, nint a) => Get(target, Selector(selector), a);
    public static nint Send(nint target, string selector, nint a, nint b) => Get(target, Selector(selector), a, b);
    public static nint Send(nint target, string selector, nint a, nint b, nint c) => Get(target, Selector(selector), a, b, c);
    public static nint Send(nint target, string selector, nint a, nint b, nint c, nint d) => Get(target, Selector(selector), a, b, c, d);
    public static nint Send(nint target, string selector, nint a, nint b, nint c, nint d, nint e, nint f) => Get(target, Selector(selector), a, b, c, d, e, f);
    public static nint GetObject(nint target, string selector, double value) => GetWithDouble(target, Selector(selector), value);
    public static void Send(nint target, string selector, bool on) => SetBool(target, Selector(selector), on ? (byte)1 : (byte)0);
    public static void Send(nint target, string selector, double value) => SetDouble(target, Selector(selector), value);
    public static void Send(nint target, string selector, Area area) => SetArea(target, Selector(selector), area);
    public static void Send(nint target, string selector, Area area, nint a, nint b) => SetArea(target, Selector(selector), area, a, b);
    public static nint GetObject(nint target, string selector, Area area, nint a, nint b, nint c) => GetWithArea(target, Selector(selector), area, a, b, c);
    public static void Send(nint target, string selector, Time time) => SetTime(target, Selector(selector), time);
    public static nint Send(nint target, string selector, Range range, nint* error) => GetRange(target, Selector(selector), range, error);
    public static bool Is(nint target, string selector) => GetBool(target, Selector(selector)) != 0;
    public static bool Is(nint target, string selector, nint a) => GetBool(target, Selector(selector), a) != 0;
    public static bool Is(nint target, string selector, nint a, nint b, nint c) => GetBool(target, Selector(selector), a, b, c) != 0;
    public static bool Is(nint target, string selector, nint a, nint b, nint c, nint d) => GetBool(target, Selector(selector), a, b, c, d) != 0;
    public static double Number(nint target, string selector) => GetDouble(target, Selector(selector));
    public static PointD Place(nint target, string selector) => GetPoint(target, Selector(selector));
    public static SizeD Extent(nint target, string selector) => GetSize(target, Selector(selector));

    public static Area Bounds(nint target, string selector)
    {
        if (RuntimeInformation.ProcessArchitecture == Architecture.Arm64)
            return GetArea(target, Selector(selector));
        GetAreaIntel(out var area, target, Selector(selector));
        return area;
    }

    public static Area Bounds(nint target, string selector, Area area)
    {
        if (RuntimeInformation.ProcessArchitecture == Architecture.Arm64)
            return GetArea(target, Selector(selector), area);
        GetAreaIntel(out var result, target, Selector(selector), area);
        return result;
    }

    public static bool Has(nint target, string selector) => target != 0 && Is(target, "respondsToSelector:", Selector(selector));

    /// <summary>A new object that the caller owns. Give it back with <see cref="Release"/>.</summary>
    public static nint New(nint type) => Send(Send(type, "alloc"), "init");

    // Text and lists

    public static nint Text(string text)
    {
        fixed (char* characters = text)
            return Send(CFStringCreateWithCharacters(0, characters, text.Length), "autorelease");
    }

    public static string? Text(nint text)
    {
        if (text == 0)
            return null;
        var utf8 = Send(text, "UTF8String");
        return Marshal.PtrToStringUTF8(utf8);
    }

    public static nint File(string path) => Send(Class("NSURL"), "fileURLWithPath:", Text(path));

    public static nint List(params ReadOnlySpan<nint> items)
    {
        fixed (nint* first = items)
            return Send(Class("NSArray"), "arrayWithObjects:count:", (nint)first, items.Length);
    }

    public static IEnumerable<nint> Items(nint list)
    {
        nint count = list == 0 ? 0 : Send(list, "count");
        for (nint i = 0; i < count; i++)
            yield return Send(list, "objectAtIndex:", i);
    }

    public static string Problem(nint error) => error == 0 ? "" : Text(Send(error, "localizedDescription")) ?? "";

    /// <summary>What the frameworks make for a moment goes away at the end of this.</summary>
    public static T Pool<T>(Func<T> work)
    {
        var pool = objc_autoreleasePoolPush();
        try
        {
            return work();
        }
        finally
        {
            objc_autoreleasePoolPop(pool);
        }
    }

    public static void Pool(Action work) => Pool(() => { work(); return true; });

    public static void Release(nint value)
    {
        if (value != 0)
            CFRelease(value);
    }

    public static nint Retain(nint value) => value == 0 ? 0 : CFRetain(value);

    // Functions that the frameworks call back

    [StructLayout(LayoutKind.Sequential)]
    private struct BlockLayout
    {
        public nint Class;
        public int Flags, Reserved;
        public nint Invoke;
        public BlockAbout* About;
        public nint Work;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct BlockAbout
    {
        public nuint Reserved, Size;
    }

    private static readonly nint GlobalBlock = NativeLibrary.GetExport(NativeLibrary.Load("/usr/lib/libSystem.B.dylib"), "_NSConcreteGlobalBlock");
    private static readonly BlockAbout* About = MakeAbout();

    private static BlockAbout* MakeAbout()
    {
        var about = (BlockAbout*)NativeMemory.AllocZeroed((nuint)sizeof(BlockAbout));
        about->Size = (nuint)sizeof(BlockLayout);
        return about;
    }

    /// <summary>
    /// A block that hands on up to two objects or numbers. One that is <paramref name="once"/> frees itself after the
    /// call, and the others stay for as long as the program runs.
    /// </summary>
    public static nint Block(Action<nint, nint> work, bool once = true)
    {
        const int isGlobal = 1 << 28;
        var block = (BlockLayout*)NativeMemory.AllocZeroed((nuint)sizeof(BlockLayout));
        delegate* unmanaged<BlockLayout*, nint, nint, void> invoke = once ? &InvokeOnce : &Invoke;
        *block = new BlockLayout { Class = GlobalBlock, Flags = isGlobal, Invoke = (nint)invoke, About = About, Work = GCHandle.ToIntPtr(GCHandle.Alloc(work)) };
        return (nint)block;
    }

    [UnmanagedCallersOnly]
    private static void Invoke(BlockLayout* block, nint a, nint b) => Run((Action<nint, nint>)GCHandle.FromIntPtr(block->Work).Target!, a, b);

    [UnmanagedCallersOnly]
    private static void InvokeOnce(BlockLayout* block, nint a, nint b)
    {
        var handle = GCHandle.FromIntPtr(block->Work);
        var work = (Action<nint, nint>)handle.Target!;
        handle.Free();
        // Not the memory of the block itself: whoever calls it may still look at it afterwards. It is 40 bytes.
        Run(work, a, b);
    }

    private static void Run(Action<nint, nint> work, nint a, nint b)
    {
        try
        {
            work(a, b);
        }
        catch (Exception ex)
        {
            // An exception must not go through code that is not ours.
            Services.AppDiagnostics.LogError("mac.callback", ex);
        }
    }

    /// <summary>Calls something that answers later with a value and an error, and waits for that. The caller owns the value.</summary>
    public static nint Await(Action<nint> call, TimeSpan timeout)
    {
        var answer = new TaskCompletionSource<nint>(TaskCreationOptions.RunContinuationsAsynchronously);
        call(Block((value, error) =>
        {
            if (error != 0 || value == 0)
                answer.TrySetException(new InvalidOperationException(Problem(error)));
            else
                answer.TrySetResult(Retain(value));
        }));
        return answer.Task.Wait(timeout) ? answer.Task.Result : throw new TimeoutException("macOS did not answer.");
    }

    /// <summary>The same for what only answers with an error, or with none.</summary>
    public static void AwaitDone(Action<nint> call, TimeSpan timeout)
    {
        var answer = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
        call(Block((error, _) =>
        {
            if (error != 0)
                answer.TrySetException(new InvalidOperationException(Problem(error)));
            else
                answer.TrySetResult();
        }));
        if (!answer.Task.Wait(timeout))
            throw new TimeoutException("macOS did not answer.");
    }

    /// <summary>A class of our own with one method, for frameworks that want an object to talk to.</summary>
    public static nint DefineClass(string name, string selector, nint method, string signature) => DefineClass(name, Class("NSObject"), (selector, method, signature));

    public static nint DefineClass(string name, nint parent, params ReadOnlySpan<(string Selector, nint Method, string Signature)> methods)
    {
        var type = objc_allocateClassPair(parent, name, 0);
        foreach (var (selector, method, signature) in methods)
            class_addMethod(type, Selector(selector), method, signature);
        objc_registerClassPair(type);
        return type;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct AsParent
    {
        public nint Target, Type;
    }

    /// <summary>What the class above one of our own would answer.</summary>
    public static nint SendToParent(nint target, nint parent, string selector, PointD place)
    {
        var super = new AsParent { Target = target, Type = parent };
        return GetFromParent(&super, Selector(selector), place);
    }

    public static nint SendToParent(nint target, nint parent, string selector, nint value)
    {
        var super = new AsParent { Target = target, Type = parent };
        return GetFromParent(&super, Selector(selector), value);
    }

    [DllImport(Runtime)] private static extern nint objc_getClass(string name);
    [DllImport(Runtime)] private static extern nint sel_registerName(string name);
    [DllImport(Runtime)] private static extern nint objc_allocateClassPair(nint parent, string name, nint extra);
    [DllImport(Runtime)] private static extern void objc_registerClassPair(nint type);
    [DllImport(Runtime)] private static extern byte class_addMethod(nint type, nint selector, nint method, string signature);
    [DllImport(Runtime)] private static extern nint objc_autoreleasePoolPush();
    [DllImport(Runtime)] private static extern void objc_autoreleasePoolPop(nint pool);
    [DllImport(Runtime, EntryPoint = "objc_msgSend")] private static extern nint Get(nint target, nint selector);
    [DllImport(Runtime, EntryPoint = "objc_msgSend")] private static extern nint Get(nint target, nint selector, nint a);
    [DllImport(Runtime, EntryPoint = "objc_msgSend")] private static extern nint Get(nint target, nint selector, nint a, nint b);
    [DllImport(Runtime, EntryPoint = "objc_msgSend")] private static extern nint Get(nint target, nint selector, nint a, nint b, nint c);
    [DllImport(Runtime, EntryPoint = "objc_msgSend")] private static extern nint Get(nint target, nint selector, nint a, nint b, nint c, nint d);
    [DllImport(Runtime, EntryPoint = "objc_msgSend")] private static extern nint Get(nint target, nint selector, nint a, nint b, nint c, nint d, nint e, nint f);
    [DllImport(Runtime, EntryPoint = "objc_msgSend")] private static extern nint GetWithDouble(nint target, nint selector, double value);
    [DllImport(Runtime, EntryPoint = "objc_msgSend")] private static extern nint GetRange(nint target, nint selector, Range range, nint* error);
    [DllImport(Runtime, EntryPoint = "objc_msgSend")] private static extern void SetBool(nint target, nint selector, byte value);
    [DllImport(Runtime, EntryPoint = "objc_msgSend")] private static extern void SetDouble(nint target, nint selector, double value);
    [DllImport(Runtime, EntryPoint = "objc_msgSend")] private static extern void SetArea(nint target, nint selector, Area area);
    [DllImport(Runtime, EntryPoint = "objc_msgSend")] private static extern void SetArea(nint target, nint selector, Area area, nint a, nint b);
    [DllImport(Runtime, EntryPoint = "objc_msgSend")] private static extern nint GetWithArea(nint target, nint selector, Area area, nint a, nint b, nint c);
    [DllImport(Runtime, EntryPoint = "objc_msgSend")] private static extern void SetTime(nint target, nint selector, Time time);
    [DllImport(Runtime, EntryPoint = "objc_msgSend")] private static extern byte GetBool(nint target, nint selector);
    [DllImport(Runtime, EntryPoint = "objc_msgSend")] private static extern byte GetBool(nint target, nint selector, nint a);
    [DllImport(Runtime, EntryPoint = "objc_msgSend")] private static extern byte GetBool(nint target, nint selector, nint a, nint b, nint c);
    [DllImport(Runtime, EntryPoint = "objc_msgSend")] private static extern byte GetBool(nint target, nint selector, nint a, nint b, nint c, nint d);
    [DllImport(Runtime, EntryPoint = "objc_msgSend")] private static extern double GetDouble(nint target, nint selector);
    [DllImport(Runtime, EntryPoint = "objc_msgSend")] private static extern PointD GetPoint(nint target, nint selector);
    [DllImport(Runtime, EntryPoint = "objc_msgSend")] private static extern SizeD GetSize(nint target, nint selector);
    [DllImport(Runtime, EntryPoint = "objc_msgSend")] private static extern Area GetArea(nint target, nint selector);
    [DllImport(Runtime, EntryPoint = "objc_msgSend_stret")] private static extern void GetAreaIntel(out Area area, nint target, nint selector);
    [DllImport(Runtime, EntryPoint = "objc_msgSend")] private static extern Area GetArea(nint target, nint selector, Area area);
    [DllImport(Runtime, EntryPoint = "objc_msgSend_stret")] private static extern void GetAreaIntel(out Area result, nint target, nint selector, Area area);
    [DllImport(Runtime, EntryPoint = "objc_msgSendSuper")] private static extern nint GetFromParent(AsParent* target, nint selector, PointD place);
    [DllImport(Runtime, EntryPoint = "objc_msgSendSuper")] private static extern nint GetFromParent(AsParent* target, nint selector, nint value);
    [DllImport(CoreFoundation)] private static extern nint CFStringCreateWithCharacters(nint allocator, char* text, nint length);
    [DllImport(CoreFoundation)] private static extern void CFRelease(nint value);
    [DllImport(CoreFoundation)] private static extern nint CFRetain(nint value);
}
