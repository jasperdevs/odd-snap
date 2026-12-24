const e={html:`<p>Use a delay. Start the screenshot first, open the menu while it counts down, and the picture is taken with the menu still open.</p>
<p>The shortcut is what gets in the way. Many menus close as soon as you press a key or click somewhere else, and a tooltip goes away when the mouse moves. With a delay, your hands are already off the keyboard when it counts.</p>
<h2 id="with-oddsnap">With OddSnap</h2>
<p>OddSnap can wait 3, 5, or 10 seconds. It works the same on Windows, Mac, and Linux.</p>
<p><picture><source media="(prefers-reduced-motion: reduce)" srcset="/assets/site/delay-still.webp" /><img src="/assets/site/delay.webp" alt="Setting a delay, then opening a menu while it counts down" width="1200" height="800" loading="lazy" decoding="async" /></picture></p>
<ol>
<li><a href="/downloads/">Install OddSnap</a>. It&#39;s free and has no account.</li>
<li>In its settings, open <strong>Capture</strong> and set <strong>Capture delay</strong> to <strong>3 seconds</strong>.</li>
<li>Press <span class="press"><kbd>Alt</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd></span> (Mac: <span class="press"><kbd>Option</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd></span>). A small message counts down.</li>
<li>Open the menu, or rest the mouse on the button until the tooltip shows, and don&#39;t move.</li>
<li>At zero, the screen freezes with the menu in it. Now take your time and drag over the part you want.</li>
</ol>
<p>Step 5 is what makes it easy. The menu is part of a still picture by then, so it can&#39;t close while you select.</p>
<p>The delay stays on until you set it back to <strong>None</strong>. If you document software often, that may be what you want.</p>
<h2 id="how-long-should-it-be">How long should it be?</h2>
<ul>
<li><strong>3 seconds</strong> for a right-click menu or a tooltip.</li>
<li><strong>5 seconds</strong> for a menu inside a menu.</li>
<li><strong>10 seconds</strong> when you have to click through a few steps, or switch to another window first.</li>
</ul>
<p>Practice the way to the menu once before you start, so you don&#39;t have to look for it while the time runs.</p>
<h2 id="tricky-cases">Tricky cases</h2>
<ul>
<li><strong>The tooltip vanishes after a moment.</strong> Some only stay for a few seconds. Wait with the mouse next to the button and move onto it when the count reaches 1.</li>
<li><strong>You want to see the mouse pointer too.</strong> Turn on <strong>Show cursor in captures and recordings</strong> in OddSnap&#39;s settings. It makes clear which button the tooltip belongs to.</li>
<li><strong>The menu opens over something private.</strong> Cover it before you share. A filled box is safer than blur, and here is <a href="/blog/is-blur-enough-to-hide-text/">why</a>.</li>
<li><strong>It needs several clicks to explain.</strong> Record it instead. <a href="/blog/record-screen-as-gif/">A short GIF</a> shows the way to the menu, not only the menu.</li>
</ul>
<h2 id="point-at-the-right-line">Point at the right line</h2>
<p>A picture of a long menu leaves people searching. Put an arrow or a number next to the line you mean. You can draw it while the screen is frozen, before you select the area. Or open the picture later in the editor, and move the arrow again if it&#39;s in the wrong spot.</p>
<p><picture><source media="(prefers-reduced-motion: reduce)" srcset="/assets/site/steps-still.webp" /><img src="/assets/site/steps.webp" alt="Arrows and numbered steps on a screenshot" width="1200" height="800" loading="lazy" decoding="async" /></picture></p>
<h2 id="other-ways">Other ways</h2>
<p><strong>On a Mac</strong>, you often need no delay. Open the menu, press <span class="press"><kbd>Shift</kbd>+<kbd>Cmd</kbd>+<kbd>4</kbd></span>, then <span class="press"><kbd>Space</kbd></span>, and click the menu. You get just the menu, without the rest of the screen. For a tooltip, use the timer under <strong>Options</strong> in <span class="press"><kbd>Shift</kbd>+<kbd>Cmd</kbd>+<kbd>5</kbd></span>.</p>
<p><strong>On Windows 11</strong>, open Snipping Tool, click <strong>Delay</strong>, choose 1 to 5 seconds, and select <strong>New</strong>. The delay is in the app&#39;s window, so open that instead of pressing <span class="press"><kbd>Win</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd></span>.</p>
<p><strong>On KDE Plasma</strong>, set <strong>Delay</strong> in Spectacle. In its mode for the window under the pointer, it can also capture only the open menu.</p>
<h2 id="questions">Questions</h2>
<h3 id="why-does-the-menu-close-when-i-press-the-shortcut">Why does the menu close when I press the shortcut?</h3>
<p>Many menus are made to close when you press a key or go to another window, and a screenshot shortcut can do both. It depends on the app, so one menu may stay open while another is gone at once. A delay works for either kind.</p>
<h3 id="can-i-take-the-same-menu-again-without-starting-over">Can I take the same menu again without starting over?</h3>
<p>The area, yes. Give <strong>Last captured region</strong> a shortcut under <strong>Tools</strong> in OddSnap, and it takes the exact same spot again. The delay works for that too.</p>
<h3 id="does-it-work-for-a-list-that-is-longer-than-the-screen">Does it work for a list that is longer than the screen?</h3>
<p>A delay only catches what you can see. For a long list that stays open, use <a href="/blog/scrolling-screenshot-windows-11/">a scrolling screenshot</a>.</p>
<footer class="sources"><h2 id="sources">Sources</h2>
<ul>
<li><a href="https://support.microsoft.com/en-us/windows/use-snipping-tool-to-capture-screenshots-00246869-1843-655f-f220-97299b865f6b" target="_blank" rel="noopener noreferrer">Use Snipping Tool to capture screenshots, Microsoft</a></li>
<li><a href="https://support.apple.com/en-us/102646" target="_blank" rel="noopener noreferrer">Take a screenshot on your Mac, Apple</a></li>
<li><a href="https://support.apple.com/guide/mac-help/take-a-screenshot-mh26782/mac" target="_blank" rel="noopener noreferrer">Take screenshots or screen recordings on Mac, Apple</a></li>
<li><a href="https://github.com/KDE/spectacle/blob/master/doc/index.docbook" target="_blank" rel="noopener noreferrer">The Spectacle Handbook, KDE</a></li>
</ul>
</footer>`};export{e as default};
