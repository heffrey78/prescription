export interface Folder {
  id: string;
  name: string;
  parent_id: string | null;
  created_at: string;
  updated_at: string;
}

export interface FolderWithChildren {
  folder: Folder;
  children: FolderWithChildren[];
}

export interface NewFolder {
  name: string;
  parent_id: string | null;
}