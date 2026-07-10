import { createContext } from 'react';

export type ThemeMode = 'dark' | 'light' | 'system';

export type ThemeContextValue = {
  theme: ThemeMode;
  setTheme: (theme: ThemeMode) => void;
  resolvedTheme: 'dark' | 'light';
};

export const ThemeContext = createContext<ThemeContextValue | undefined>(undefined);
