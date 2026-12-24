const e={html:`<p>On Wayland, an app can&#39;t look at the screen by itself. It has to ask your desktop, and if an app doesn&#39;t ask, or the desktop has nobody to answer, you get an error or a black picture instead of a screenshot.</p>
<p>So most problems are solved in one of three places: the part of the desktop that answers, the permission you gave, or the shortcut.</p>
<h2 id="is-it-wayland-at-all">Is it Wayland at all?</h2>
<p>Open a terminal and type:</p>
<p><code>echo $XDG_SESSION_TYPE</code></p>
<p>It answers <code>wayland</code> or <code>x11</code>. With <code>x11</code>, apps can read the screen directly, and the cause is usually something else.</p>
<h2 id="why-it-works-like-this">Why it works like this</h2>
<p>With the older X11, every program can see every other window and every key you press. That&#39;s handy for a screenshot tool, and just as handy for a program that spies on you.</p>
<p>Wayland stops that. Your desktop takes the picture and hands it to the app. The part that does this for all apps is called the <strong>desktop portal</strong>, in packages named <code>xdg-desktop-portal</code>. Global shortcuts are locked down in the same way.</p>
<h2 id="if-the-picture-is-black-or-you-get-an-error">If the picture is black, or you get an error</h2>
<ol>
<li><strong>Update the app.</strong> Old versions may still try to read the screen themselves. Flameshot, for example, mainly uses the portal since version 14.</li>
<li><strong>Check that the portal is installed.</strong> You need two packages: <code>xdg-desktop-portal</code>, and the one for your desktop. That&#39;s <code>xdg-desktop-portal-gnome</code>, <code>xdg-desktop-portal-kde</code>, or <code>xdg-desktop-portal-hyprland</code>.</li>
<li><strong>Log out and in again,</strong> so that the portal starts fresh.</li>
<li><strong>Check the permission.</strong> If you clicked &quot;no&quot; the first time, the desktop can remember it and never ask again. Look for the app in your system settings and allow screenshots there. If there is no switch for Flameshot, its help page has commands that bring the question back.</li>
<li><strong>Try the tool of your desktop.</strong> If <span class="press"><kbd>Print</kbd></span> works on GNOME or KDE, the desktop is fine and the app is the problem. More about those keys is in <a href="/blog/screenshot-linux/">how to take a screenshot on Linux</a>.</li>
</ol>
<h2 id="if-the-shortcut-does-nothing">If the shortcut does nothing</h2>
<p>An app can&#39;t listen for keys on Wayland either. Newer desktops let apps ask for shortcuts through the portal, and then you decide which keys they get.</p>
<p>If that doesn&#39;t work, make the shortcut yourself. Open the keyboard settings of your desktop, add a custom shortcut, and give it the command of the app. For Flameshot that&#39;s <code>flameshot gui</code>. Ksnip says plainly that its own shortcuts don&#39;t work on Wayland, so there you need this too.</p>
<h2 id="how-oddsnap-does-it">How OddSnap does it</h2>
<p><picture><source media="(prefers-reduced-motion: reduce)" srcset="/assets/site/select-still.webp" /><img src="/assets/site/select.webp" alt="Selecting an area of the screen" width="1200" height="800" loading="lazy" decoding="async" /></picture></p>
<p><a href="/downloads/">OddSnap</a> is free and works on Wayland and X11. On Wayland it does this:</p>
<ul>
<li><strong>Pictures</strong> come from the portal. If your desktop asks for permission, allow it.</li>
<li><strong>Shortcuts on KDE</strong> are registered with KDE itself. You also find them in KDE&#39;s shortcut settings.</li>
<li><strong>Shortcuts on GNOME</strong> go through the portal from version 48. On older versions, like the one in Ubuntu 24.04, OddSnap adds them to the custom shortcuts in your keyboard settings.</li>
<li><strong>Shortcuts elsewhere</strong> depend on the portal of your desktop. If they don&#39;t work, add one yourself with the path of the AppImage and the word <code>capture</code> behind it. There are more words, like <code>text</code>, <code>color</code>, and <code>record</code>.</li>
<li><strong>Recording</strong> asks once which monitors it may see and remembers your answer. It needs GStreamer. On Ubuntu and Debian, the packages are <code>gstreamer1.0-tools</code> and <code>gstreamer1.0-pipewire</code>.</li>
</ul>
<p>Some things don&#39;t work there:</p>
<ul>
<li>Pointing at a window to select it works only for apps that still run through X11. For the others, drag over the area.</li>
<li>Clicks and keys can&#39;t be shown in a recording.</li>
<li>OddSnap needs Xwayland for its own windows. If your system runs without it, it doesn&#39;t start.</li>
</ul>
<h2 id="other-ways">Other ways</h2>
<p>If you want the fewest surprises, use what comes with your desktop. It belongs to the desktop and doesn&#39;t need to ask. <strong>GNOME</strong> has a simple tool for pictures and recordings. <strong>Spectacle</strong> on KDE does a lot more: it draws, records, and reads text since Plasma 6.6. It has no scrolling capture, and KDE closed the request for one.</p>
<p>Among other apps, <strong>Flameshot</strong> is good at quick drawings. On Wayland it asks which monitor you want to capture first. If you miss something in it, here are <a href="/blog/flameshot-alternatives/">alternatives to Flameshot</a>.</p>
<h2 id="questions">Questions</h2>
<h3 id="why-does-it-ask-me-every-time">Why does it ask me every time?</h3>
<p>That is up to the desktop. Flameshot&#39;s help page says GNOME has done this since version 41 to screenshot apps that aren&#39;t its own, and that an app can&#39;t turn it off.</p>
<h3 id="should-i-go-back-to-x11">Should I go back to X11?</h3>
<p>Only if you depend on something that doesn&#39;t work on Wayland. You lose the protection, so try the steps above first.</p>
<footer class="sources"><h2 id="sources">Sources</h2>
<ul>
<li><a href="https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.Screenshot.html" target="_blank" rel="noopener noreferrer">Screenshot portal</a> and <a href="https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.GlobalShortcuts.html" target="_blank" rel="noopener noreferrer">global shortcuts portal, XDG Desktop Portal</a></li>
<li><a href="https://flameshot.org/docs/guide/wayland-help/" target="_blank" rel="noopener noreferrer">Wayland help, Flameshot</a> and <a href="https://github.com/flameshot-org/flameshot/releases" target="_blank" rel="noopener noreferrer">its releases</a></li>
<li><a href="https://github.com/ksnip/ksnip" target="_blank" rel="noopener noreferrer">Ksnip and its known issues</a></li>
<li><a href="https://help.gnome.org/users/gnome-help/stable/screen-shot-record.html" target="_blank" rel="noopener noreferrer">Take a screenshot or record the screen, GNOME</a></li>
<li><a href="https://blogs.kde.org/2025/11/15/this-week-in-plasma-ocr-in-spectacle-and-many-ui-improvements/" target="_blank" rel="noopener noreferrer">Text recognition in Spectacle</a> and <a href="https://bugs.kde.org/show_bug.cgi?id=450719" target="_blank" rel="noopener noreferrer">the request for scrolling, KDE</a></li>
<li><a href="https://github.com/jasperdevs/odd-snap" target="_blank" rel="noopener noreferrer">Source code of OddSnap for Linux</a></li>
</ul>
</footer>`};export{e as default};
