// Re-export types from the editor
export type { Tab, Theme } from '$editor';

// Velt-specific types
export interface AppSettings {
  showMenuIcons: boolean;
  currentTheme: string;
  autoSave: boolean;
  autoSaveDelay: number;
  fontSize: number;
  fontFamily: string;
  tabSize: number;
  wordWrap: boolean;
  showInvisibles: boolean;
  autoIndent: boolean;
  zoomLevel: number; // 100 = 100%
}
