// Jediné místo, kde UI mluví s aplikací Apparel Studio (Tauri, složka apparel-studio/).
// Příkazy a události popisuje apparel-studio/docs/ARCHITECTURE.md, „Commands for the interface“.
// V obyčejném prohlížeči místo aplikace odpovídá models/sample.js.

const tauri = window.__TAURI__

/** Bez aplikace běží UI na ukázkových datech, nic skutečného se nepočítá ani neukládá. */
export const IS_SAMPLE = !tauri

const sample = tauri ? null : await import('./models/sample.js')

// Backend odmítá větou pro člověka, ne objektem Error.
const invoke = async (name, args) => {
  try {
    return await (tauri ? tauri.core.invoke(name, args) : sample.invoke(name, args))
  } catch (error) {
    throw error instanceof Error ? error : new Error(String(error))
  }
}

/** Událost z backendu. Posluchač se neodhlašuje: každý se přihlásí jednou při startu. */
export const on = (name, handler) =>
  tauri ? tauri.event.listen(name, event => handler(event.payload)) : sample.listen(name, handler)

/* ---------- Model ---------- */

/** Uloží bajty obrázku a vrátí cestu pro generate. */
export const savePicture = bytes => invoke('save_picture', bytes)

/** Fáze výpočtu chodí v události generate-progress. */
export const generate = ({ imagePath, preset, options }) => invoke('generate_3d', { imagePath, preset, options })

/** Každá úprava vrátí nové mesh_id, původní model zůstává v knihovně. */
export const refine = (meshId, instruction) => invoke('refine_3d', { meshId, instruction })

export const validate = meshId => invoke('validate_mesh', { meshId })

/** GLB jako ArrayBuffer: metry, +Y nahoru, předek k +Z. */
export const preview = meshId => invoke('preview_mesh', { meshId })

/** Formát stl, 3mf, glb nebo obj. Vrátí cestu k souboru. */
export const save = (meshId, format, options) => invoke('export_mesh', { meshId, format, options })

export const library = () => invoke('list_library')

/* ---------- Modely AI, průvodce a nastavení ---------- */

export const wizard = () => invoke('wizard_state')
export const finishWizard = () => invoke('finish_wizard')
export const models = () => invoke('get_models_status')

/** Průběh chodí v události download-progress. Přerušené stahování naváže. */
export const downloadModel = id => invoke('download_model', { id })
export const deleteModel = id => invoke('delete_model', { id })

export const connectClient = client => invoke('register_mcp', { client })
export const skills = () => invoke('list_skills')
export const tokenStats = () => invoke('get_token_stats')
export const setChannel = channel => invoke('set_update_channel', { channel })
export const checkUpdate = () => invoke('check_update')

/** Průběh chodí v události update-progress. Po dokončení se aplikace sama restartuje. */
export const installUpdate = () => invoke('install_update')
