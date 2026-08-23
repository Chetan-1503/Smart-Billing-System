import React, { createContext, useContext, useEffect, useState } from 'react';

export type ThemeMode = 'dark' | 'light';

export interface AccentPreset {
  name: string;
  label: string;
  primary: string;
  secondary: string;
}

export const ACCENTS: AccentPreset[] = [
<<<<<<< HEAD
  { name: 'teal', label: 'Teal', primary: '#00d4aa', secondary: '#00b4d8' },
  { name: 'blue', label: 'Ocean', primary: '#3b82f6', secondary: '#60a5fa' },
  { name: 'violet', label: 'Violet', primary: '#8b5cf6', secondary: '#c084fc' },
  { name: 'amber', label: 'Amber', primary: '#f59e0b', secondary: '#fbbf24' },
  { name: 'rose', label: 'Rose', primary: '#ec4899', secondary: '#f472b6' },
=======
  { name: 'emerald', label: 'S Mart Green', primary: '#16a34a', secondary: '#15803d' },
  { name: 'blue', label: 'Retail Blue', primary: '#2563eb', secondary: '#3b82f6' },
  { name: 'teal', label: 'Teal', primary: '#00d4aa', secondary: '#00b4d8' },
  { name: 'violet', label: 'Violet', primary: '#8b5cf6', secondary: '#c084fc' },
  { name: 'amber', label: 'Amber', primary: '#f59e0b', secondary: '#fbbf24' },
>>>>>>> version-2
];

const DEFAULT_ACCENT = ACCENTS[0];

interface ThemeContextValue {
  mode: ThemeMode;
  accent: AccentPreset;
  setMode: (mode: ThemeMode) => void;
  toggleMode: () => void;
  setAccentByName: (name: string) => void;
}

const ThemeContext = createContext<ThemeContextValue>({
<<<<<<< HEAD
  mode: 'dark',
=======
  mode: 'light',
>>>>>>> version-2
  accent: DEFAULT_ACCENT,
  setMode: () => {},
  toggleMode: () => {},
  setAccentByName: () => {},
});

const hexToRgb = (hex: string): [number, number, number] => {
  const value = hex.replace('#', '');
  return [
    parseInt(value.slice(0, 2), 16),
    parseInt(value.slice(2, 4), 16),
    parseInt(value.slice(4, 6), 16),
  ];
};

const rgba = (hex: string, alpha: number): string => {
  const [r, g, b] = hexToRgb(hex);
  return `rgba(${r}, ${g}, ${b}, ${alpha})`;
};

/** Perceived luminance 0..1 — decides whether text on the accent should be dark or white. */
const luminance = (hex: string): number => {
  const [r, g, b] = hexToRgb(hex).map((v) => v / 255);
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};

const applyTheme = (mode: ThemeMode, accent: AccentPreset) => {
  const root = document.documentElement;
  root.dataset.theme = mode;
  root.style.setProperty('--accent-primary', accent.primary);
  root.style.setProperty('--accent-secondary', accent.secondary);
  root.style.setProperty('--accent-gradient', `linear-gradient(135deg, ${accent.primary}, ${accent.secondary})`);
  root.style.setProperty('--accent-glow', rgba(accent.primary, 0.15));
  root.style.setProperty('--accent-glow-strong', rgba(accent.primary, 0.35));
  root.style.setProperty('--accent-glow-soft', rgba(accent.primary, 0.25));
  root.style.setProperty('--border-focus', rgba(accent.primary, 0.5));
  root.style.setProperty('--text-inverse', luminance(accent.primary) > 0.55 ? '#0f1117' : '#ffffff');
};

const loadSaved = (): { mode: ThemeMode; accent: AccentPreset } => {
<<<<<<< HEAD
  let mode: ThemeMode = 'dark';
=======
  let mode: ThemeMode = 'light';
>>>>>>> version-2
  let accent = DEFAULT_ACCENT;
  try {
    const savedMode = localStorage.getItem('smart_theme_mode');
    if (savedMode === 'light' || savedMode === 'dark') mode = savedMode;
    const savedAccent = localStorage.getItem('smart_theme_accent');
    if (savedAccent && ACCENTS.some((a) => a.name === savedAccent)) {
      accent = ACCENTS.find((a) => a.name === savedAccent)!;
    }
  } catch {
    /* private browsing etc. */
  }
  return { mode, accent };
};

export const ThemeProvider: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const initial = loadSaved();
  const [mode, setModeState] = useState<ThemeMode>(initial.mode);
  const [accent, setAccentState] = useState<AccentPreset>(initial.accent);

  useEffect(() => {
    applyTheme(mode, accent);
    try {
      localStorage.setItem('smart_theme_mode', mode);
      localStorage.setItem('smart_theme_accent', accent.name);
    } catch {
      /* ignore */
    }
  }, [mode, accent]);

  const setMode = (next: ThemeMode) => setModeState(next);
  const toggleMode = () => setModeState((m) => (m === 'dark' ? 'light' : 'dark'));
  const setAccentByName = (name: string) => {
    const preset = ACCENTS.find((a) => a.name === name);
    if (preset) setAccentState(preset);
  };

  return (
    <ThemeContext.Provider value={{ mode, accent, setMode, toggleMode, setAccentByName }}>
      {children}
    </ThemeContext.Provider>
  );
};

// eslint-disable-next-line react-refresh/only-export-components
export const useTheme = () => useContext(ThemeContext);
