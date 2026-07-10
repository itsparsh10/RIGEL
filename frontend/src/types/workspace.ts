export type WorkspaceSectionKey =
  | 'overview'
  | 'chat'
  | 'settings'
  | 'models'
  | 'files'
  | 'plugins'
  | 'terminal';

export type WorkspaceSection = {
  key: WorkspaceSectionKey;
  label: string;
  description: string;
  status: string;
};
