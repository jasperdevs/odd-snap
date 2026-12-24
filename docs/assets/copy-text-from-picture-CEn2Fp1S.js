const e={html:`<p>Put the picture on your screen, press <span class="press"><kbd>Alt</kbd>+<kbd>Shift</kbd>+<kbd>T</kbd></span> in OddSnap, and drag over the words. The text is read on your own computer, and you can paste it anywhere.</p>
<p>It doesn&#39;t have to be a picture file. Anything you can see works: a paused video, a scanned letter, a slide in a meeting, or an error message that won&#39;t let you select its text.</p>
<h2 id="copy-text-with-oddsnap">Copy text with OddSnap</h2>
<p><picture><source media="(prefers-reduced-motion: reduce)" srcset="/assets/site/ocr-still.webp" /><img src="/assets/site/ocr.webp" alt="Dragging over words on the screen to copy them" width="1200" height="800" loading="lazy" decoding="async" /></picture></p>
<ol>
<li><a href="/downloads/">Install OddSnap</a>. It&#39;s free for Windows, Mac, and Linux.</li>
<li>Open the picture, so that you can see the text.</li>
<li>Press <span class="press"><kbd>Alt</kbd>+<kbd>Shift</kbd>+<kbd>T</kbd></span>. On a Mac, that&#39;s <span class="press"><kbd>Option</kbd>+<kbd>Shift</kbd>+<kbd>T</kbd></span>.</li>
<li>Drag over the words you need. Leave out what you don&#39;t.</li>
<li>Check the text, copy it, and paste it where you want it.</li>
</ol>
<p>If you never want to see the window with the result, turn on <strong>Copy text right away</strong> in settings. What you copied stays in the history, so you can find it again later.</p>
<p><strong>On Linux,</strong> install Tesseract first. It&#39;s in your software manager as <code>tesseract-ocr</code> or <code>tesseract</code>. On Windows and Mac, OddSnap uses the text recognition that&#39;s already there.</p>
<p>You can also have the text translated, on your computer or with Google Translate if you add your own key.</p>
<h2 id="when-the-text-comes-out-wrong">When the text comes out wrong</h2>
<p>Reading text from pixels is always a guess. You can make it a good one:</p>
<ul>
<li><strong>Zoom in first.</strong> Small text is hard to read. Make the picture or the page larger, then copy again.</li>
<li><strong>Select less.</strong> Take one column at a time. If you drag over two, the lines can get mixed up.</li>
<li><strong>Turn it upright.</strong> A photo of a page that lies at an angle is harder to read. Rotate it first.</li>
<li><strong>Check the language.</strong> The computer needs to know the language of the text. On Windows, you add languages in the system settings. On Linux, you install the language for Tesseract.</li>
<li><strong>Look at the characters that look alike.</strong> O and 0, l and 1, or rn and m. In a password, a serial number, or a bank number, compare every single one.</li>
</ul>
<p>Handwriting and decorative letters are hit and miss. For a few words, typing is faster.</p>
<h2 id="other-ways">Other ways</h2>
<p><strong>Windows.</strong> <span class="press"><kbd>Win</kbd>+<kbd>Shift</kbd>+<kbd>T</kbd></span> lets you select an area and takes the text from it. If you already have a screenshot open in Snipping Tool, choose <strong>Text actions</strong>. It has one thing worth knowing: <strong>Copy as table</strong>, which keeps rows and columns for Excel.</p>
<p><strong>Mac.</strong> Open the picture in Preview, drag over the text, Control-click it, and choose <strong>Copy Text</strong>. If you can&#39;t select anything, choose <strong>Tools</strong>, then <strong>Text Selection</strong>. This is for picture files, so for something on your screen you&#39;d <a href="/blog/screenshot-mac/">take a screenshot</a> first.</p>
<p><strong>Linux with KDE.</strong> Spectacle, the screenshot tool, can read text since Plasma 6.6. It uses Tesseract too.</p>
<h2 id="questions">Questions</h2>
<h3 id="is-the-picture-uploaded-somewhere">Is the picture uploaded somewhere?</h3>
<p>Not with OddSnap. It reads the text on your computer and also works offline. Only Google Translate, if you choose it, gets the text to translate. Websites that turn pictures into text are different: you have to send them the picture. Keep that in mind for letters, contracts, and IDs.</p>
<h3 id="can-i-copy-text-from-a-pdf-that-is-a-scan">Can I copy text from a PDF that is a scan?</h3>
<p>Yes. Open it so that you can see the page, then drag over it like over any picture. For a long document you&#39;d have to do this page by page, and a program made for scans is a better choice.</p>
<h3 id="can-i-copy-a-link-from-a-qr-code">Can I copy a link from a QR code?</h3>
<p>Yes, but with another tool in the toolbar. Here is <a href="/blog/scan-qr-code-on-screen/">how to scan a QR code on your screen</a>.</p>
<footer class="sources"><h2 id="sources">Sources</h2>
<ul>
<li><a href="https://support.microsoft.com/en-us/windows/use-snipping-tool-to-capture-screenshots-00246869-1843-655f-f220-97299b865f6b" target="_blank" rel="noopener noreferrer">Use Snipping Tool to capture screenshots, Microsoft</a></li>
<li><a href="https://support.microsoft.com/en-us/windows/keyboard-shortcuts-in-windows-dcc61a57-8ff0-cffe-9796-cb9706c75eec" target="_blank" rel="noopener noreferrer">Keyboard shortcuts in Windows, Microsoft</a></li>
<li><a href="https://support.apple.com/guide/preview/interact-with-text-in-a-photo-prvw625a5b2c/mac" target="_blank" rel="noopener noreferrer">Interact with text in a photo in Preview, Apple</a></li>
<li><a href="https://blogs.kde.org/2025/11/15/this-week-in-plasma-ocr-in-spectacle-and-many-ui-improvements/" target="_blank" rel="noopener noreferrer">Text recognition in Spectacle, KDE</a></li>
</ul>
</footer>`};export{e as default};
