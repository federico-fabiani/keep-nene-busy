/**
 * In sviluppo, se la pagina viene aperta in un browser normale (fuori da Tauri),
 * il blocco viene simulato per poter provare l'interfaccia senza rischi.
 */
export const isPreview = import.meta.env.DEV && !('__TAURI_INTERNALS__' in window);

export const APP_VERSION = '0.3.0';
