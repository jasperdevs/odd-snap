const common = { width: 18, height: 18, viewBox: "0 0 24 24", "aria-hidden": true } as const;
const line = { ...common, fill: "none", stroke: "currentColor", strokeWidth: 2, strokeLinecap: "round", strokeLinejoin: "round" } as const;

export const DownloadIcon = () => <svg {...line}><path d="M12 3v12m0 0 5-5m-5 5-5-5M5 21h14" /></svg>;
export const PlayIcon = () => <svg {...common} fill="currentColor"><path d="M8 5v14l11-7z" /></svg>;
export const PauseIcon = () => <svg {...common} fill="currentColor"><path d="M7 5h3.500v14H7zM13.500 5H17v14h-3.500z" /></svg>;
export const YesIcon = () => <svg {...line}><path d="m5 12.500 4.500 4.500L19 7.500" /></svg>;
export const PartlyIcon = () => <svg {...line}><path d="M6 12h12" /></svg>;
export const NoIcon = () => <svg {...line}><path d="m7 7 10 10M17 7 7 17" /></svg>;
/** The tools in the window at the top of the home page. */
export const toolIcons = {
  scrolling: <svg {...line}><path pathLength={1} d="M6 3h12v11M6 3v11M12 9v12m0 0 4-4m-4 4-4-4" /></svg>,
  private: <svg {...line}><path pathLength={1} d="M4 6h16M4 18h9" /><path pathLength={1} d="M4 12h16" strokeWidth="5" strokeLinecap="butt" /></svg>,
  steps: <svg {...line}><path pathLength={1} d="M5 19 19 5m0 0H9m10 0v10" /></svg>,
  ocr: <svg {...line}><path pathLength={1} d="M4 8V4h4M16 4h4v4M20 16v4h-4M8 20H4v-4M8 9h8M12 9v7" /></svg>,
  recording: <svg {...line}><circle pathLength={1} cx="12" cy="12" r="9" /><circle cx="12" cy="12" r="4" fill="currentColor" stroke="none" /></svg>,
};
export const GitHubIcon = () => (
  <svg {...common} viewBox="0 0 16 16" fill="currentColor">
    <path d="M8 0C3.58 0 0 3.58 0 8c0 3.54 2.29 6.53 5.47 7.59.4.07.55-.17.55-.38 0-.19-.01-.82-.01-1.49-2.01.37-2.53-.49-2.69-.94-.09-.23-.48-.94-.82-1.13-.28-.15-.68-.52-.01-.53.63-.01 1.08.58 1.23.82.72 1.21 1.87.87 2.33.66.07-.52.28-.87.51-1.07-1.78-.2-3.64-.89-3.64-3.95 0-.87.31-1.59.82-2.15-.08-.2-.36-1.02.08-2.12 0 0 .67-.21 2.2.82.64-.18 1.32-.27 2-.27s1.36.09 2 .27c1.53-1.04 2.2-.82 2.2-.82.44 1.1.16 1.92.08 2.12.51.56.82 1.27.82 2.15 0 3.07-1.87 3.75-3.65 3.95.29.25.54.73.54 1.48 0 1.07-.01 1.93-.01 2.2 0 .21.15.46.55.38A8.01 8.01 0 0 0 16 8c0-4.42-3.58-8-8-8" />
  </svg>
);
