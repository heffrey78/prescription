import { writable } from 'svelte/store';
import { invoke } from '@tauri-apps/api/core';
import type { Folder, FolderWithChildren, NewFolder } from '$lib/types/folders';

export const folderTree = writable<FolderWithChildren[]>([]);
export const selectedFolderId = writable<string | null>(null);

export class FolderService {
  static async getFolderTree(): Promise<FolderWithChildren[]> {
    return invoke('get_folder_tree');
  }

  static async createFolder(folderData: NewFolder): Promise<Folder> {
    return invoke('create_folder', { newFolder: folderData });
  }

  static async updateFolder(
    id: string,
    name?: string,
    parentId?: string | null
  ): Promise<boolean> {
    return invoke('update_folder', {
      id,
      name: name || null,
      parentId: parentId !== undefined ? parentId : null
    });
  }

  static async deleteFolder(
    id: string,
    moveEntriesTo?: string
  ): Promise<boolean> {
    return invoke('delete_folder', {
      id,
      moveEntriesTo: moveEntriesTo || null
    });
  }

  static async moveEntryToFolder(
    entryId: string,
    folderId: string | null
  ): Promise<boolean> {
    return invoke('move_entry_to_folder', {
      entryId,
      folderId
    });
  }

  static async refreshFolderTree() {
    const tree = await this.getFolderTree();
    folderTree.set(tree);
  }
}