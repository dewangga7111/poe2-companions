// Typed wrappers around Tauri commands defined in src-tauri/src/lib.rs.
import { invoke } from '@tauri-apps/api/core'

export type AppInfo = {
  version: string
  os: string
  arch: string
  debug: boolean
}

export const appInfo = () => invoke<AppInfo>('app_info')
