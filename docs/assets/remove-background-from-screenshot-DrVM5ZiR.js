const e={html:`<p>Choose <strong>Sticker</strong> in OddSnap and drag over what you want to cut out. It removes the background on your own computer and gives you the subject by itself, ready to paste.</p>
<p>You don&#39;t have to save a picture first. It works on whatever is on your screen.</p>
<h2 id="set-it-up-once">Set it up once</h2>
<p>OddSnap needs a model, which is the part that knows what is subject and what is background.</p>
<ol>
<li><a href="/downloads/">Install OddSnap</a> for Windows, Mac, or Linux. It&#39;s free.</li>
<li>Open settings and go to <strong>Stickers</strong>.</li>
<li>Choose <strong>Local (CPU/GPU)</strong> as the provider, so your pictures stay on your computer.</li>
<li>Pick a model and download it. There is a fast one, a balanced one, and one with high quality. Start with the balanced one, and change it if the edges aren&#39;t good.</li>
</ol>
<p>There, you can also turn on a white outline and a shadow. Leave both off if you only want the clean cut-out.</p>
<h2 id="cut-something-out">Cut something out</h2>
<p><picture><source media="(prefers-reduced-motion: reduce)" srcset="/assets/site/stickers-still.webp" /><img src="/assets/site/stickers.webp" alt="A subject cut out of its background as a sticker" width="1200" height="800" loading="lazy" decoding="async" /></picture></p>
<ol>
<li>Press <span class="press"><kbd>Alt</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd></span>, or <span class="press"><kbd>Option</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd></span> on a Mac, and choose <strong>Sticker</strong> in the toolbar.</li>
<li>Drag over the subject. Leave a little space around it.</li>
<li>Wait a moment. The sticker is copied and appears in the preview.</li>
<li>Paste it into a chat, a slide, or a design.</li>
</ol>
<p>Did it miss a spot, or keep too much? Open the sticker in the editor. With <strong>Bring back</strong> you brush lost parts in again, and with <strong>Erase</strong> you remove what shouldn&#39;t be there.</p>
<h2 id="what-cuts-out-well">What cuts out well</h2>
<p>A model looks for one thing that stands out. That works well for people, animals, products, and logos on a calm background.</p>
<p>It&#39;s harder with hair, glass, smoke, and things that have the same color as what is behind them. A larger picture helps, so zoom in before you select.</p>
<p>A screenshot full of text and buttons is the wrong job for it. There is no clear subject, and parts of the text can disappear.</p>
<h2 id="if-you-mean-the-desktop-behind-a-window">If you mean the desktop behind a window</h2>
<p>Maybe you don&#39;t need a cut-out at all. If you have a window with a messy desktop around it, there is an easier way:</p>
<ul>
<li><strong>Capture only the window.</strong> In OddSnap, point at the window and click, instead of dragging around it.</li>
<li><strong>Put something nicer behind it.</strong> OddSnap can place a screenshot on a soft color or on your wallpaper, with round corners and a shadow. That&#39;s under <strong>Background</strong> in the editor.</li>
</ul>
<h2 id="why-your-cut-out-has-a-white-or-black-background">Why your cut-out has a white or black background</h2>
<p>The see-through part was there and got lost on the way. Usually it&#39;s one of these:</p>
<ul>
<li><strong>It was saved as a JPEG.</strong> That format can&#39;t be see-through. Use PNG or WebP.</li>
<li><strong>The app you pasted it into fills it.</strong> Some chats turn every picture into a JPEG. Send it as a file instead.</li>
<li><strong>You took a screenshot of the cut-out.</strong> Then you have a picture of it, with whatever was behind it. Use the file itself.</li>
</ul>
<p>A gray checkerboard is fine if you see it in an editor: it stands for &quot;nothing here&quot;. If you see it after pasting, somebody drew it into the picture, and it&#39;s fake.</p>
<h2 id="other-ways">Other ways</h2>
<p><strong>Mac.</strong> For a picture you already have, open it in Preview and click <strong>Remove Background</strong>. It asks to turn the picture into a PNG. Choose <strong>File</strong>, then <strong>Duplicate</strong> first if you want to keep the original. There is nothing to download.</p>
<p><strong>Windows.</strong> ShareX has a background remover under <strong>Tools</strong>. It runs on your computer too, but you find and download the model yourself and put it in a folder. The one ShareX recommends is about 1 GB. More about it is in <a href="/blog/sharex-alternatives/">ShareX alternatives</a>.</p>
<p><strong>Websites</strong> do this without installing anything, but they get your picture. OddSnap can use two of them, Remove.bg and Photoroom, if you add your own key. Then the picture is sent there as well.</p>
<h2 id="questions">Questions</h2>
<h3 id="does-it-work-without-the-internet">Does it work without the internet?</h3>
<p>Yes, once the model is downloaded, as long as you use a local one.</p>
<h3 id="do-i-need-a-fast-graphics-card">Do I need a fast graphics card?</h3>
<p>No. The models also run on the normal processor. There is an option for NVIDIA cards, and that one installs Python as well.</p>
<h3 id="may-i-cut-out-any-picture-i-find">May I cut out any picture I find?</h3>
<p>Cutting it out doesn&#39;t make it yours. Before you use somebody else&#39;s picture on a website, in a shop, or in an ad, ask for permission.</p>
<p>Look for private text in what you cut out, too. OddSnap can <a href="/blog/hide-private-info-in-screenshots/">hide private info</a> by itself in screenshots, but not in stickers.</p>
<footer class="sources"><h2 id="sources">Sources</h2>
<ul>
<li><a href="https://support.apple.com/guide/preview/remove-a-background-or-extract-an-image-prvw15636/mac" target="_blank" rel="noopener noreferrer">Remove a background in Preview, Apple</a></li>
<li><a href="https://getsharex.com/docs/background-remover" target="_blank" rel="noopener noreferrer">Background remover, ShareX</a></li>
</ul>
</footer>`};export{e as default};
