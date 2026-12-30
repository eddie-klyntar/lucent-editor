export interface StyleDef {
  id: string;
  name: string;
  description: string;
  flags: { toolbar: boolean; toolbarLabels: boolean; status: boolean; explorerAllowed: boolean };
  vars: Record<string, string>;
}

export const STYLES: StyleDef[] = [
  {
    id: "minimal", name: "Minimal",
    description: "Document first. Icon-only toolbar, explorer hidden by default.",
    flags: { toolbar: true, toolbarLabels: false, status: true, explorerAllowed: false },
    vars: { "--titlebar-h": "38px", "--toolbar-h": "40px", "--tab-h": "34px", "--status-h": "24px", "--explorer-w": "210px", "--pad": "8px", "--gap": "6px", "--radius": "10px", "--chrome-font": "12px" },
  },
  {
    id: "balanced", name: "Balanced",
    description: "Recommended. Restrained toolbar, optional explorer, comfortable spacing.",
    flags: { toolbar: true, toolbarLabels: true, status: true, explorerAllowed: true },
    vars: { "--titlebar-h": "42px", "--toolbar-h": "44px", "--tab-h": "36px", "--status-h": "26px", "--explorer-w": "232px", "--pad": "12px", "--gap": "8px", "--radius": "12px", "--chrome-font": "13px" },
  },
  {
    id: "compact", name: "Compact",
    description: "Tighter chrome and panels; more document area on small screens.",
    flags: { toolbar: true, toolbarLabels: false, status: true, explorerAllowed: true },
    vars: { "--titlebar-h": "36px", "--toolbar-h": "38px", "--tab-h": "32px", "--status-h": "24px", "--explorer-w": "200px", "--pad": "6px", "--gap": "4px", "--radius": "8px", "--chrome-font": "12px" },
  },
  {
    id: "comfortable", name: "Comfortable",
    description: "Larger controls and spacing; roomier reading.",
    flags: { toolbar: true, toolbarLabels: true, status: true, explorerAllowed: true },
    vars: { "--titlebar-h": "46px", "--toolbar-h": "50px", "--tab-h": "40px", "--status-h": "28px", "--explorer-w": "248px", "--pad": "16px", "--gap": "12px", "--radius": "16px", "--chrome-font": "14px" },
  },
  {
    id: "focus", name: "Focus",
    description: "Explorer and chrome hidden. Just the document, tabs, and an exit control.",
    flags: { toolbar: false, toolbarLabels: false, status: false, explorerAllowed: false },
    vars: { "--titlebar-h": "38px", "--toolbar-h": "0px", "--tab-h": "34px", "--status-h": "0px", "--explorer-w": "0px", "--pad": "10px", "--gap": "6px", "--radius": "12px", "--chrome-font": "12px" },
  },
];

export const STYLE_IDS = STYLES.map((s) => s.id);
export const getStyle = (id: string): StyleDef => STYLES.find((s) => s.id === id) ?? STYLES[1];

export function applyStyle(styleId: string, reducedMotion: boolean, uiScale: number): void {
  const style = getStyle(styleId);
  const root = document.documentElement;
  Object.entries(style.vars).forEach(([k, v]) => root.style.setProperty(k, v));
  root.dataset.style = style.id;
  root.dataset.motion = reducedMotion ? "reduced" : "full";
  root.style.setProperty("--ui-scale", String(uiScale));
  root.style.setProperty("zoom", String(uiScale));
}
