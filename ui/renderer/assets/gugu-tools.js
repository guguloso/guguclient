// Gugu Client — player tools UI (Settings → Roblox / Tools, FastFlag profiles).
// Hand-written module: shares React and the design-system components with the
// main bundle through its exports. Texts live in STRINGS (pt-BR, en, es).
import {
  E as React,
  B as Button,
  I as Input,
  x as cn,
  F as toast,
  G as useTranslation,
  A as logger,
  C as ConfirmationDialog,
  GuguSwitch as Switch,
  GuguSelect as Select,
  GuguSelectTrigger as SelectTrigger,
  GuguSelectValue as SelectValue,
  GuguSelectContent as SelectContent,
  GuguSelectItem as SelectItem,
  GuguSlider as Slider,
  GuguSettingsGroup as SettingsGroup,
  GuguSettingsItem as SettingsItem
} from "./index-Hd8rcnh0.js";

const h = React.createElement;
const { useCallback, useEffect, useMemo, useRef, useState } = React;

const STRINGS = {
  "pt-BR": {
    robloxIntro: "Estas são as opções do menu Esc do Roblox. Valem para todas as instâncias e entram na próxima vez que o jogo abrir.",
    robloxMissing: "O Roblox ainda não criou o arquivo de configurações. Abra o jogo uma vez e volte aqui.",
    robloxOpen: "Feche o Roblox para editar: ele regrava estas opções ao sair.",
    reload: "Recarregar",
    graphics: "Gráficos", audioInput: "Som e controles", interface: "Interface", protection: "Proteção",
    FramerateCap: "Limite de FPS", FramerateCapD: "Limite do próprio Roblox. Funciona mesmo quando a FastFlag de FPS é ignorada.",
    fpsDefault: "Padrão do Roblox", fpsValue: "{n} FPS",
    SavedQualityLevel: "Qualidade gráfica", SavedQualityLevelD: "Automática ou um nível fixo de 1 a 10.", qualityAuto: "Automática", qualityLevel: "Nível {n}",
    Fullscreen: "Tela cheia", FullscreenD: "Abrir o jogo em tela cheia.",
    VignetteEnabled: "Vinheta", VignetteEnabledD: "Escurecimento nas bordas da tela.",
    PerformanceStatsVisible: "Estatísticas de desempenho", PerformanceStatsVisibleD: "Mostrar FPS, ping e memória no topo do jogo.",
    MasterVolume: "Volume", MasterVolumeD: "Volume geral do jogo.",
    MouseSensitivity: "Sensibilidade da câmera", MouseSensitivityD: "Velocidade da câmera com o mouse.",
    CameraYInverted: "Inverter câmera vertical", CameraYInvertedD: "Mouse para cima olha para baixo.",
    PreferredTransparency: "Transparência da interface", PreferredTransparencyD: "Fundo do chat e da lista de jogadores.",
    PreferredTextSize: "Tamanho do texto", PreferredTextSizeD: "Texto dos menus do Roblox.",
    text1: "Normal", text2: "Grande", text3: "Maior", text4: "Máximo",
    ReducedMotion: "Reduzir movimento", ReducedMotionD: "Menos animações nos menus.",
    ChatVisible: "Mostrar chat", ChatVisibleD: "Janela de chat aberta ao entrar.",
    PlayerNamesEnabled: "Mostrar nomes", PlayerNamesEnabledD: "Nomes acima dos jogadores.",
    lock: "Travar configurações", lockD: "Impede o Roblox de trocar estes valores. Mudanças feitas no menu Esc não serão salvas.",
    restore: "Restaurar original", restoreD: "Volta ao arquivo de antes da primeira edição feita aqui.", restoreAction: "Restaurar",
    saved: "Salvo", failed: "Não deu certo",
    sessions: "Janelas abertas", sessionsEmpty: "Nenhum Roblox aberto agora.", untracked: "Aberto fora do Gugu",
    close: "Fechar", closeTitle: "Fechar este Roblox?", closeBody: "O jogo fecha na hora e o que não foi salvo se perde.", cancel: "Cancelar",
    tile: "Organizar em grade", tiled: "{n} janelas organizadas", autoTile: "Organizar ao abrir", autoTileD: "Com dois ou mais Roblox abertos, coloca as janelas em grade.",
    playing: "Jogando",
    rejoin: "Reconectar sozinho", rejoinD: "Volta ao servidor quando a conexão cai ou você é desconectado por ficar parado. Precisa do rastreamento de atividade ligado.",
    stream: "Modo stream", streamD: "Esconde o nome do jogo no título da janela e no Discord.",
    region: "Avisar a região do servidor", regionD: "Mostra a cidade do servidor ao entrar. Envia o ID do jogo e do servidor ao serviço RoValra, sem dados da sua conta.",
    captures: "Bloquear capturas do Roblox", capturesD: "Desliga a foto e a gravação do próprio Roblox. As capturas do Gugu continuam, e as que você já tem ficam guardadas.",
    companions: "Apps junto com o jogo", companionsEmpty: "Escolha programas para abrir junto com o Roblox, como um gravador ou um player de música.",
    addApp: "Adicionar app", args: "Argumentos (opcional)", autoClose: "Fechar junto", remove: "Remover", appExists: "Este app já está na lista.",
    more: "Atalhos e canais",
    shortcut: "Atalho na área de trabalho", shortcutD: "Cole o link ou o ID do jogo.", shortcutPlaceholder: "Link ou ID do jogo", create: "Criar", shortcutDone: "Atalho criado: {name}",
    channel: "Canal do Roblox", channelD: "Adiciona um canal de testes à lista de versões. Canais que não são o LIVE podem ser instáveis.", channelPlaceholder: "Nome do canal", add: "Adicionar", channelDone: "Canal adicionado, versão {version}",
    maintenance: "Manutenção",
    logs: "Apagar logs antigos", logsD: "Remove logs do Roblox e do Gugu ao abrir o launcher.", never: "Nunca", days: "Mais de {n} dias", cleanNow: "Limpar agora", cleaned: "Arquivos apagados: {n} ({size})",
    doctor: "Diagnóstico", doctorD: "Confere conexão, versões, conta e FastFlags.", run: "Verificar", running: "Verificando...",
    d_dataFolder: "Pasta de dados", d_instanceVersions: "Versões das instâncias", d_account: "Conta conectada", d_robloxSettingsLock: "Configurações do Roblox", d_flags: "FastFlags", d_robloxApi: "Site do Roblox", d_robloxVersions: "Serviço de versões", d_robloxDownloads: "Servidor de downloads", d_updates: "Atualizações do Gugu",
    s_ok: "OK", s_warn: "Atenção", s_fail: "Falhou", s_info: "Aviso",
    m_versionsMissing: "Sem versão instalada: {detail}", m_noAccount: "Nenhuma conta conectada", m_locked: "Travadas por você na aba Roblox", m_flagsUnknown: "Não foi possível ler a lista permitida", m_flagsIgnored: "Ignoradas pelo Roblox: {detail}", m_timeout: "Sem resposta",
    flagProfiles: "Perfis e importação", profile: "Aplicar perfil", saveAs: "Salvar como perfil", profileName: "Nome do perfil", save: "Salvar", deleteProfile: "Apagar perfil", profileSaved: "Perfil salvo: {name}", profileApplied: "Perfil aplicado. Salve para usar.",
    importFrom: "Importar de {name} ({n})", importFile: "Importar arquivo", imported: "Flags importadas: {n}. Salve para usar.",
    allChecking: "Conferindo a lista do Roblox...", allUnknown: "Não deu para ler a lista de flags permitidas do Roblox agora.", allOk: "Todas as flags estão na lista permitida do Roblox.", allBad: "Fora da lista permitida, o Roblox ignora ({n}):", clean: "Remover ignoradas", retry: "Tentar de novo",
    e_robloxRunning: "Feche o Roblox primeiro.", e_settingsMissing: "Arquivo de configurações não encontrado.", e_settingsWriteFailed: "Não foi possível gravar o arquivo.", e_invalidValue: "Valor inválido.", e_noBackup: "Não há cópia para restaurar.", e_captureBlockFailed: "Não foi possível mexer na pasta de capturas.", e_flagImportFailed: "Arquivo de FastFlags inválido.", e_invalidPlace: "Cole um link ou ID de jogo válido.", e_shortcutFailed: "Não foi possível criar o atalho.", e_invalidChannel: "Use só letras, números, - e _.", e_channelExists: "Este canal já está na lista.", e_channelUnavailable: "O Roblox não liberou este canal para você."
  },
  en: {
    robloxIntro: "These are the options in Roblox's Esc menu. They apply to every instance the next time the game opens.",
    robloxMissing: "Roblox hasn't created its settings file yet. Open the game once and come back.",
    robloxOpen: "Close Roblox to edit: it rewrites these options when it exits.",
    reload: "Reload",
    graphics: "Graphics", audioInput: "Sound and controls", interface: "Interface", protection: "Protection",
    FramerateCap: "FPS limit", FramerateCapD: "Roblox's own limit. Works even when the FPS FastFlag is ignored.",
    fpsDefault: "Roblox default", fpsValue: "{n} FPS",
    SavedQualityLevel: "Graphics quality", SavedQualityLevelD: "Automatic, or a fixed level from 1 to 10.", qualityAuto: "Automatic", qualityLevel: "Level {n}",
    Fullscreen: "Fullscreen", FullscreenD: "Open the game in fullscreen.",
    VignetteEnabled: "Vignette", VignetteEnabledD: "Darkens the edges of the screen.",
    PerformanceStatsVisible: "Performance stats", PerformanceStatsVisibleD: "Show FPS, ping and memory at the top of the game.",
    MasterVolume: "Volume", MasterVolumeD: "Overall game volume.",
    MouseSensitivity: "Camera sensitivity", MouseSensitivityD: "How fast the camera follows the mouse.",
    CameraYInverted: "Invert vertical camera", CameraYInvertedD: "Moving the mouse up looks down.",
    PreferredTransparency: "Interface transparency", PreferredTransparencyD: "Background of the chat and player list.",
    PreferredTextSize: "Text size", PreferredTextSizeD: "Text in Roblox menus.",
    text1: "Normal", text2: "Large", text3: "Larger", text4: "Largest",
    ReducedMotion: "Reduce motion", ReducedMotionD: "Fewer animations in menus.",
    ChatVisible: "Show chat", ChatVisibleD: "Chat window open when you join.",
    PlayerNamesEnabled: "Show names", PlayerNamesEnabledD: "Names above players.",
    lock: "Lock settings", lockD: "Stops Roblox from changing these values. Changes made in the Esc menu won't be saved.",
    restore: "Restore original", restoreD: "Goes back to the file as it was before the first edit made here.", restoreAction: "Restore",
    saved: "Saved", failed: "That didn't work",
    sessions: "Open windows", sessionsEmpty: "No Roblox window is open.", untracked: "Opened outside Gugu",
    close: "Close", closeTitle: "Close this Roblox?", closeBody: "The game closes right away and unsaved progress is lost.", cancel: "Cancel",
    tile: "Arrange in a grid", tiled: "{n} windows arranged", autoTile: "Arrange on launch", autoTileD: "With two or more Roblox windows open, places them in a grid.",
    playing: "While playing",
    rejoin: "Rejoin automatically", rejoinD: "Returns to the server when the connection drops or you're disconnected for being idle. Needs activity tracking on.",
    stream: "Stream mode", streamD: "Hides the game name in the window title and on Discord.",
    region: "Show server region", regionD: "Shows the server's city when you join. Sends the game and server IDs to the RoValra service, with no account data.",
    captures: "Block Roblox captures", capturesD: "Turns off Roblox's own screenshots and recordings. Gugu captures keep working, and the ones you already have are kept.",
    companions: "Apps alongside the game", companionsEmpty: "Choose programs to open with Roblox, such as a recorder or a music player.",
    addApp: "Add app", args: "Arguments (optional)", autoClose: "Close together", remove: "Remove", appExists: "This app is already in the list.",
    more: "Shortcuts and channels",
    shortcut: "Desktop shortcut", shortcutD: "Paste the game's link or ID.", shortcutPlaceholder: "Game link or ID", create: "Create", shortcutDone: "Shortcut created: {name}",
    channel: "Roblox channel", channelD: "Adds a test channel to the versions list. Channels other than LIVE may be unstable.", channelPlaceholder: "Channel name", add: "Add", channelDone: "Channel added, version {version}",
    maintenance: "Maintenance",
    logs: "Delete old logs", logsD: "Removes Roblox and Gugu logs when the launcher opens.", never: "Never", days: "Older than {n} days", cleanNow: "Clean now", cleaned: "Files deleted: {n} ({size})",
    doctor: "Diagnostics", doctorD: "Checks connection, versions, account and FastFlags.", run: "Check", running: "Checking...",
    d_dataFolder: "Data folder", d_instanceVersions: "Instance versions", d_account: "Signed-in account", d_robloxSettingsLock: "Roblox settings", d_flags: "FastFlags", d_robloxApi: "Roblox website", d_robloxVersions: "Version service", d_robloxDownloads: "Download server", d_updates: "Gugu updates",
    s_ok: "OK", s_warn: "Check", s_fail: "Failed", s_info: "Note",
    m_versionsMissing: "No version installed: {detail}", m_noAccount: "No account signed in", m_locked: "Locked by you in the Roblox tab", m_flagsUnknown: "Couldn't read the allowed list", m_flagsIgnored: "Ignored by Roblox: {detail}", m_timeout: "No response",
    flagProfiles: "Profiles and import", profile: "Apply profile", saveAs: "Save as profile", profileName: "Profile name", save: "Save", deleteProfile: "Delete profile", profileSaved: "Profile saved: {name}", profileApplied: "Profile applied. Save to use it.",
    importFrom: "Import from {name} ({n})", importFile: "Import file", imported: "Flags imported: {n}. Save to use them.",
    allChecking: "Checking Roblox's list...", allUnknown: "Couldn't read Roblox's list of allowed flags right now.", allOk: "Every flag is on Roblox's allowed list.", allBad: "Not on the allowed list, Roblox ignores ({n}):", clean: "Remove ignored", retry: "Try again",
    e_robloxRunning: "Close Roblox first.", e_settingsMissing: "Settings file not found.", e_settingsWriteFailed: "Couldn't write the file.", e_invalidValue: "Invalid value.", e_noBackup: "There is no copy to restore.", e_captureBlockFailed: "Couldn't change the captures folder.", e_flagImportFailed: "Invalid FastFlags file.", e_invalidPlace: "Paste a valid game link or ID.", e_shortcutFailed: "Couldn't create the shortcut.", e_invalidChannel: "Use only letters, numbers, - and _.", e_channelExists: "This channel is already in the list.", e_channelUnavailable: "Roblox didn't make this channel available to you."
  },
  es: {
    robloxIntro: "Estas son las opciones del menú Esc de Roblox. Se aplican a todas las instancias la próxima vez que se abra el juego.",
    robloxMissing: "Roblox aún no ha creado su archivo de configuración. Abre el juego una vez y vuelve.",
    robloxOpen: "Cierra Roblox para editar: reescribe estas opciones al salir.",
    reload: "Recargar",
    graphics: "Gráficos", audioInput: "Sonido y controles", interface: "Interfaz", protection: "Protección",
    FramerateCap: "Límite de FPS", FramerateCapD: "Límite del propio Roblox. Funciona aunque se ignore la FastFlag de FPS.",
    fpsDefault: "Predeterminado de Roblox", fpsValue: "{n} FPS",
    SavedQualityLevel: "Calidad gráfica", SavedQualityLevelD: "Automática o un nivel fijo del 1 al 10.", qualityAuto: "Automática", qualityLevel: "Nivel {n}",
    Fullscreen: "Pantalla completa", FullscreenD: "Abrir el juego en pantalla completa.",
    VignetteEnabled: "Viñeta", VignetteEnabledD: "Oscurece los bordes de la pantalla.",
    PerformanceStatsVisible: "Estadísticas de rendimiento", PerformanceStatsVisibleD: "Mostrar FPS, ping y memoria en la parte superior.",
    MasterVolume: "Volumen", MasterVolumeD: "Volumen general del juego.",
    MouseSensitivity: "Sensibilidad de la cámara", MouseSensitivityD: "Velocidad de la cámara con el ratón.",
    CameraYInverted: "Invertir cámara vertical", CameraYInvertedD: "Mover el ratón hacia arriba mira hacia abajo.",
    PreferredTransparency: "Transparencia de la interfaz", PreferredTransparencyD: "Fondo del chat y de la lista de jugadores.",
    PreferredTextSize: "Tamaño del texto", PreferredTextSizeD: "Texto de los menús de Roblox.",
    text1: "Normal", text2: "Grande", text3: "Más grande", text4: "Máximo",
    ReducedMotion: "Reducir movimiento", ReducedMotionD: "Menos animaciones en los menús.",
    ChatVisible: "Mostrar chat", ChatVisibleD: "Ventana de chat abierta al entrar.",
    PlayerNamesEnabled: "Mostrar nombres", PlayerNamesEnabledD: "Nombres sobre los jugadores.",
    lock: "Bloquear configuración", lockD: "Impide que Roblox cambie estos valores. Los cambios del menú Esc no se guardarán.",
    restore: "Restaurar original", restoreD: "Vuelve al archivo anterior a la primera edición hecha aquí.", restoreAction: "Restaurar",
    saved: "Guardado", failed: "No funcionó",
    sessions: "Ventanas abiertas", sessionsEmpty: "No hay ningún Roblox abierto.", untracked: "Abierto fuera de Gugu",
    close: "Cerrar", closeTitle: "¿Cerrar este Roblox?", closeBody: "El juego se cierra al instante y se pierde lo que no se guardó.", cancel: "Cancelar",
    tile: "Organizar en cuadrícula", tiled: "{n} ventanas organizadas", autoTile: "Organizar al abrir", autoTileD: "Con dos o más Roblox abiertos, coloca las ventanas en cuadrícula.",
    playing: "Mientras juegas",
    rejoin: "Reconectar solo", rejoinD: "Vuelve al servidor si se cae la conexión o te desconectan por inactividad. Requiere el seguimiento de actividad.",
    stream: "Modo stream", streamD: "Oculta el nombre del juego en el título de la ventana y en Discord.",
    region: "Avisar la región del servidor", regionD: "Muestra la ciudad del servidor al entrar. Envía el ID del juego y del servidor al servicio RoValra, sin datos de tu cuenta.",
    captures: "Bloquear capturas de Roblox", capturesD: "Desactiva las fotos y grabaciones de Roblox. Las capturas de Gugu siguen funcionando y las que ya tienes se conservan.",
    companions: "Apps junto al juego", companionsEmpty: "Elige programas para abrir con Roblox, como un grabador o un reproductor de música.",
    addApp: "Añadir app", args: "Argumentos (opcional)", autoClose: "Cerrar juntos", remove: "Quitar", appExists: "Esta app ya está en la lista.",
    more: "Accesos y canales",
    shortcut: "Acceso directo en el escritorio", shortcutD: "Pega el enlace o el ID del juego.", shortcutPlaceholder: "Enlace o ID del juego", create: "Crear", shortcutDone: "Acceso creado: {name}",
    channel: "Canal de Roblox", channelD: "Añade un canal de pruebas a la lista de versiones. Los canales distintos de LIVE pueden ser inestables.", channelPlaceholder: "Nombre del canal", add: "Añadir", channelDone: "Canal añadido, versión {version}",
    maintenance: "Mantenimiento",
    logs: "Borrar registros antiguos", logsD: "Elimina registros de Roblox y Gugu al abrir el launcher.", never: "Nunca", days: "Más de {n} días", cleanNow: "Limpiar ahora", cleaned: "Archivos borrados: {n} ({size})",
    doctor: "Diagnóstico", doctorD: "Revisa conexión, versiones, cuenta y FastFlags.", run: "Revisar", running: "Revisando...",
    d_dataFolder: "Carpeta de datos", d_instanceVersions: "Versiones de las instancias", d_account: "Cuenta conectada", d_robloxSettingsLock: "Configuración de Roblox", d_flags: "FastFlags", d_robloxApi: "Sitio de Roblox", d_robloxVersions: "Servicio de versiones", d_robloxDownloads: "Servidor de descargas", d_updates: "Actualizaciones de Gugu",
    s_ok: "OK", s_warn: "Atención", s_fail: "Falló", s_info: "Aviso",
    m_versionsMissing: "Sin versión instalada: {detail}", m_noAccount: "Ninguna cuenta conectada", m_locked: "Bloqueada por ti en la pestaña Roblox", m_flagsUnknown: "No se pudo leer la lista permitida", m_flagsIgnored: "Ignoradas por Roblox: {detail}", m_timeout: "Sin respuesta",
    flagProfiles: "Perfiles e importación", profile: "Aplicar perfil", saveAs: "Guardar como perfil", profileName: "Nombre del perfil", save: "Guardar", deleteProfile: "Borrar perfil", profileSaved: "Perfil guardado: {name}", profileApplied: "Perfil aplicado. Guarda para usarlo.",
    importFrom: "Importar de {name} ({n})", importFile: "Importar archivo", imported: "Flags importadas: {n}. Guarda para usarlas.",
    allChecking: "Revisando la lista de Roblox...", allUnknown: "No se pudo leer ahora la lista de flags permitidas de Roblox.", allOk: "Todas las flags están en la lista permitida de Roblox.", allBad: "Fuera de la lista permitida, Roblox ignora ({n}):", clean: "Quitar ignoradas", retry: "Reintentar",
    e_robloxRunning: "Cierra Roblox primero.", e_settingsMissing: "Archivo de configuración no encontrado.", e_settingsWriteFailed: "No se pudo escribir el archivo.", e_invalidValue: "Valor no válido.", e_noBackup: "No hay copia para restaurar.", e_captureBlockFailed: "No se pudo cambiar la carpeta de capturas.", e_flagImportFailed: "Archivo de FastFlags no válido.", e_invalidPlace: "Pega un enlace o ID de juego válido.", e_shortcutFailed: "No se pudo crear el acceso.", e_invalidChannel: "Usa solo letras, números, - y _.", e_channelExists: "Este canal ya está en la lista.", e_channelUnavailable: "Roblox no habilitó este canal para ti."
  }
};

function useText() {
  const { i18n } = useTranslation();
  const table = STRINGS[i18n.language] ?? STRINGS.en;
  return useCallback(
    (key, values) => {
      const text = table[key] ?? STRINGS.en[key] ?? key;
      return values ? text.replace(/\{(\w+)\}/g, (match, name) => String(values[name] ?? match)) : text;
    },
    [table]
  );
}

/** Runs a `tools:*` call, showing failures; resolves to null when it failed. */
function useCall(t) {
  return useCallback(
    async (run) => {
      try {
        const result = await run(window.api.tools);
        if (result && result.ok === false) {
          logger.warn(`[Tools] ${result.code}: ${result.message}`);
          toast({ title: t("failed"), body: t(`e_${result.code}`), isDismissable: true });
          return null;
        }
        return result;
      } catch (error) {
        logger.error("[Tools] Call failed:", error);
        toast({ title: t("failed"), body: error instanceof Error ? error.message : String(error), isDismissable: true });
        return null;
      }
    },
    [t]
  );
}

const small = (props, ...children) => h(Button, { size: "sm", type: "button", variant: "neutral", ...props }, ...children);
const note = (text) => h("p", { className: "rounded-md border border-space-a3 bg-space-2 p-4 text-sm text-space-11" }, text);

function Picker({ value, options, onChange, disabled, label, className }) {
  return h(
    Select,
    { value, onValueChange: onChange, disabled },
    h(SelectTrigger, { "aria-label": label, className: cn("w-48", className) }, h(SelectValue, { placeholder: label })),
    h(SelectContent, null, options.map(([id, text]) => h(SelectItem, { key: id, value: id }, text)))
  );
}

const formatBytes = (bytes) => bytes >= 1024 ** 3 ? `${(bytes / 1024 ** 3).toFixed(1)} GB` : `${Math.round(bytes / 1024 ** 2)} MB`;
const formatUptime = (ms) => {
  const minutes = Math.max(0, Math.floor(ms / 60000));
  return minutes >= 60 ? `${Math.floor(minutes / 60)} h ${minutes % 60} min` : `${minutes} min`;
};

// ------------------------------------------------------------ Settings → Roblox

const FPS_OPTIONS = [-1, 60, 75, 120, 144, 165, 240, 360];

function SliderRow({ value, min, max, step, format, disabled, label, onCommit }) {
  const [draft, setDraft] = useState(value);
  useEffect(() => setDraft(value), [value]);
  return h(
    "div",
    { className: "flex w-48 items-center gap-3" },
    h(Slider, { "aria-label": label, disabled, max, min, step, value: [draft], onValueChange: ([v]) => setDraft(v), onValueCommit: ([v]) => onCommit(v) }),
    h("span", { className: "w-12 shrink-0 text-right font-mono text-space-11 text-xs" }, format(draft))
  );
}

function RobloxSettings() {
  const t = useText();
  const call = useCall(t);
  const [data, setData] = useState(null);
  const load = useCallback(async () => {
    const next = await call((api) => api.getRobloxSettings());
    if (next) setData(next);
  }, [call]);
  useEffect(() => {
    load();
    window.addEventListener("focus", load);
    return () => window.removeEventListener("focus", load);
  }, [load]);

  if (!data) return null;
  if (!data.exists) {
    return h("div", { className: "space-y-3" }, note(t("robloxMissing")), small({ onClick: load }, t("reload")));
  }
  const values = data.values;
  const busy = data.robloxRunning;
  const set = async (key, value) => {
    setData((prev) => ({ ...prev, values: { ...prev.values, [key]: value } }));
    const next = await call((api) => api.setRobloxSettings({ [key]: value }));
    if (next) setData(next);
    else load();
  };
  const row = (key, control) => h(SettingsItem, { key, title: t(key), description: t(`${key}D`) }, control);
  const toggle = (key, fallback = false) =>
    row(key, h(Switch, { "aria-label": t(key), checked: values[key] ?? fallback, disabled: busy, onCheckedChange: (v) => set(key, v) }));
  const slider = (key, fallback, min, max, step, format) =>
    row(key, h(SliderRow, { label: t(key), value: Math.min(max, Math.max(min, values[key] ?? fallback)), min, max, step, format, disabled: busy, onCommit: (v) => set(key, Number(v.toFixed(2))) }));
  const percent = (v) => `${Math.round(v * 100)}%`;
  const fps = values.FramerateCap ?? -1;
  const fpsOptions = [...new Set([...FPS_OPTIONS, fps])].sort((a, b) => a - b);

  return h(
    "div",
    { className: "space-y-6" },
    note(busy ? t("robloxOpen") : t("robloxIntro")),
    h(
      SettingsGroup,
      { title: t("graphics") },
      row("FramerateCap", h(Picker, { label: t("FramerateCap"), disabled: busy, value: String(fps), onChange: (v) => set("FramerateCap", Number(v)), options: fpsOptions.map((n) => [String(n), n === -1 ? t("fpsDefault") : t("fpsValue", { n })]) })),
      row("SavedQualityLevel", h(Picker, { label: t("SavedQualityLevel"), disabled: busy, value: String(values.SavedQualityLevel ?? 0), onChange: (v) => set("SavedQualityLevel", Number(v)), options: Array.from({ length: 11 }, (_, n) => [String(n), n === 0 ? t("qualityAuto") : t("qualityLevel", { n })]) })),
      toggle("Fullscreen"),
      toggle("VignetteEnabled", true),
      toggle("PerformanceStatsVisible")
    ),
    h(
      SettingsGroup,
      { title: t("audioInput") },
      slider("MasterVolume", 1, 0, 1, 0.05, percent),
      slider("MouseSensitivity", 1, 0.05, 10, 0.05, (v) => v.toFixed(2)),
      toggle("CameraYInverted")
    ),
    h(
      SettingsGroup,
      { title: t("interface") },
      slider("PreferredTransparency", 1, 0, 1, 0.05, percent),
      row("PreferredTextSize", h(Picker, { label: t("PreferredTextSize"), disabled: busy, value: String(values.PreferredTextSize ?? 1), onChange: (v) => set("PreferredTextSize", Number(v)), options: [1, 2, 3, 4].map((n) => [String(n), t(`text${n}`)]) })),
      toggle("ReducedMotion"),
      toggle("ChatVisible", true),
      toggle("PlayerNamesEnabled", true)
    ),
    h(
      SettingsGroup,
      { title: t("protection") },
      h(SettingsItem, { title: t("lock"), description: t("lockD") }, h(Switch, {
        "aria-label": t("lock"),
        checked: data.locked,
        onCheckedChange: async (v) => {
          const next = await call((api) => api.lockRobloxSettings(v));
          if (next) setData(next);
        }
      })),
      h(SettingsItem, { title: t("restore"), description: t("restoreD") }, small({
        disabled: busy || !data.hasBackup,
        onClick: async () => {
          const next = await call((api) => api.restoreRobloxSettings());
          if (next) setData(next);
        }
      }, t("restoreAction")))
    )
  );
}

// ------------------------------------------------------------- Settings → Tools

function Sessions({ t, call }) {
  const [sessions, setSessions] = useState([]);
  const [closing, setClosing] = useState(null);
  const load = useCallback(async () => {
    try {
      setSessions(await window.api.tools.getSessions());
    } catch (error) {
      logger.warn("[Tools] Could not list sessions:", error);
    }
  }, []);
  useEffect(() => {
    load();
    const timer = setInterval(load, 5000);
    return () => clearInterval(timer);
  }, [load]);
  return h(
    SettingsGroup,
    { title: t("sessions") },
    sessions.length === 0 && note(t("sessionsEmpty")),
    sessions.map((s) => h(
      SettingsItem,
      {
        key: s.pid,
        title: s.name ?? t("untracked"),
        description: [s.startedAtMs > 0 && formatUptime(Date.now() - s.startedAtMs), s.memoryBytes > 0 && formatBytes(s.memoryBytes)].filter(Boolean).join(" · ")
      },
      small({ variant: "destructive", onClick: () => setClosing(s.pid) }, t("close"))
    )),
    sessions.length > 1 && h("div", null, small({
      onClick: async () => {
        const n = await call((api) => api.tileSessions());
        if (n) toast({ title: t("tiled", { n }) });
      }
    }, t("tile"))),
    h(ConfirmationDialog, {
      open: closing !== null,
      onOpenChange: (open) => !open && setClosing(null),
      title: t("closeTitle"),
      description: t("closeBody"),
      cancelLabel: t("cancel"),
      confirmLabel: t("close"),
      variant: "destructive",
      onConfirm: async () => {
        await call((api) => api.closeSession(closing));
        setClosing(null);
        load();
      }
    })
  );
}

function CompanionApp({ t, app, onChange, onRemove }) {
  const [args, setArgs] = useState(app.args);
  return h(
    "div",
    { className: "space-y-3 rounded-md border border-space-a3 bg-space-2 p-4" },
    h(
      "div",
      { className: "flex items-center justify-between gap-3" },
      h("div", { className: "min-w-0" }, h("p", { className: "truncate font-medium text-sm text-space-12" }, app.name), h("p", { className: "truncate text-space-11 text-xs", title: app.path }, app.path)),
      h(Switch, { "aria-label": app.name, checked: app.enabled, onCheckedChange: (enabled) => onChange({ ...app, enabled }) })
    ),
    h(
      "div",
      { className: "flex items-center gap-3" },
      h(Input, { "aria-label": t("args"), className: "flex-1", placeholder: t("args"), value: args, onChange: (e) => setArgs(e.target.value), onBlur: () => args !== app.args && onChange({ ...app, args }) }),
      h("label", { className: "flex items-center gap-2 text-space-11 text-xs" }, h(Switch, { checked: app.autoClose, onCheckedChange: (autoClose) => onChange({ ...app, autoClose }) }), t("autoClose")),
      small({ variant: "ghost", onClick: onRemove }, t("remove"))
    )
  );
}

function Companions({ t, call, apps, save }) {
  return h(
    SettingsGroup,
    { title: t("companions") },
    apps.length === 0 && note(t("companionsEmpty")),
    apps.map((app, i) => h(CompanionApp, {
      key: app.path,
      t,
      app,
      onChange: (next) => save(apps.map((a, j) => j === i ? next : a)),
      onRemove: () => save(apps.filter((_, j) => j !== i))
    })),
    h("div", null, small({
      onClick: async () => {
        const picked = await call((api) => api.pickCompanion());
        if (!picked) return;
        if (apps.some((a) => a.path === picked.path)) toast({ title: t("appExists") });
        else save([...apps, picked]);
      }
    }, t("addApp")))
  );
}

function TextAction({ t, title, description, placeholder, action, onSubmit }) {
  const [value, setValue] = useState("");
  const [busy, setBusy] = useState(false);
  const submit = async (event) => {
    event.preventDefault();
    if (busy || !value.trim()) return;
    setBusy(true);
    const done = await onSubmit(value.trim());
    setBusy(false);
    if (done) setValue("");
  };
  return h(
    SettingsItem,
    { title, description },
    h("form", { className: "flex items-center gap-2", onSubmit: submit }, h(Input, { "aria-label": title, className: "w-48", placeholder, value, onChange: (e) => setValue(e.target.value) }), small({ type: "submit", disabled: busy || !value.trim() }, action))
  );
}

const STATUS_CLASS = { ok: "text-emerald-green-11", warn: "text-shinny-gold-11", fail: "text-redstone-red-11", info: "text-space-11" };

function doctorDetail(t, { id, status, detail }) {
  if (id === "instanceVersions" && status === "warn") return t("m_versionsMissing", { detail });
  if (id === "account" && status === "warn") return t("m_noAccount");
  if (id === "robloxSettingsLock" && status === "info") return t("m_locked");
  if (id === "flags" && status === "info") return t("m_flagsUnknown");
  if (id === "flags" && status === "warn") return t("m_flagsIgnored", { detail });
  if (detail === "timeout") return t("m_timeout");
  return status === "ok" ? "" : detail;
}

function Doctor({ t, call }) {
  const [checks, setChecks] = useState(null);
  const [busy, setBusy] = useState(false);
  return h(
    React.Fragment,
    null,
    h(SettingsItem, { title: t("doctor"), description: t("doctorD") }, small({
      disabled: busy,
      onClick: async () => {
        setBusy(true);
        const result = await call((api) => api.runDoctor());
        if (result) setChecks(result);
        setBusy(false);
      }
    }, busy ? t("running") : t("run"))),
    checks && h(
      "ul",
      { className: "space-y-2 rounded-md border border-space-a3 bg-space-2 p-4" },
      checks.map((c) => h(
        "li",
        { key: c.id, className: "flex items-center justify-between gap-3 text-sm" },
        h("span", { className: "text-space-12" }, t(`d_${c.id}`)),
        h("span", { className: "min-w-0 truncate text-right text-space-11", title: c.detail }, doctorDetail(t, c), " ", h("span", { className: cn("font-medium", STATUS_CLASS[c.status]) }, t(`s_${c.status}`)))
      ))
    )
  );
}

function ToolsSettings({ settings, settingsLoading, onSetSetting }) {
  const t = useText();
  const call = useCall(t);
  const [blocked, setBlocked] = useState(false);
  useEffect(() => {
    window.api.tools.getCaptureBlock().then(setBlocked, (error) => logger.warn("[Tools] Capture block state unavailable:", error));
  }, []);
  const toggle = (id, key) => h(SettingsItem, { title: t(key), description: t(`${key}D`) }, h(Switch, { "aria-label": t(key), checked: settings[id] === true, disabled: settingsLoading, onCheckedChange: (v) => onSetSetting(id, v) }));
  const channels = settings["custom-channels"] ?? [];
  const retention = settings["log-retention-days"] ?? 0;
  const clean = async () => {
    const result = await call((api) => api.cleanLogs(retention || 7));
    if (result) toast({ title: t("cleaned", { n: result.files, size: formatBytes(result.bytes) }) });
  };
  return h(
    "div",
    { className: "space-y-6" },
    h(Sessions, { t, call }),
    h(
      SettingsGroup,
      { title: t("playing") },
      toggle("auto-tile-windows", "autoTile"),
      toggle("auto-rejoin", "rejoin"),
      toggle("stream-mode", "stream"),
      toggle("notify-server-region", "region"),
      h(SettingsItem, { title: t("captures"), description: t("capturesD") }, h(Switch, {
        "aria-label": t("captures"),
        checked: blocked,
        onCheckedChange: async (v) => {
          const result = await call((api) => api.setCaptureBlock(v));
          if (result) setBlocked(result.blocked);
        }
      }))
    ),
    h(Companions, { t, call, apps: settings["companion-apps"] ?? [], save: (apps) => onSetSetting("companion-apps", apps) }),
    h(
      SettingsGroup,
      { title: t("more") },
      h(TextAction, {
        t, title: t("shortcut"), description: t("shortcutD"), placeholder: t("shortcutPlaceholder"), action: t("create"),
        onSubmit: async (value) => {
          const result = await call((api) => api.createShortcut(value));
          if (result) toast({ title: t("shortcutDone", { name: result.name }) });
          return result;
        }
      }),
      h(TextAction, {
        t, title: t("channel"), description: t("channelD"), placeholder: t("channelPlaceholder"), action: t("add"),
        onSubmit: async (value) => {
          const result = await call((api) => api.addChannel(value));
          if (result) {
            onSetSetting("custom-channels", [...channels, value]);
            toast({ title: t("channelDone", { version: result.version }) });
          }
          return result;
        }
      }),
      channels.length > 0 && h("div", { className: "flex flex-wrap gap-2" }, channels.map((name) => small({ key: name, title: t("remove"), onClick: () => onSetSetting("custom-channels", channels.filter((c) => c !== name)) }, name, " ×")))
    ),
    h(
      SettingsGroup,
      { title: t("maintenance") },
      h(SettingsItem, { title: t("logs"), description: t("logsD") }, h(
        "div",
        { className: "flex items-center gap-2" },
        h(Picker, { label: t("logs"), value: String(retention), disabled: settingsLoading, onChange: (v) => onSetSetting("log-retention-days", Number(v)), options: [0, 1, 7, 30, 60].map((n) => [String(n), n === 0 ? t("never") : t("days", { n })]) }),
        small({ onClick: clean }, t("cleanNow"))
      )),
      h(Doctor, { t, call })
    )
  );
}

// ------------------------------------------------------- Instance → FastFlags

/** The launcher writes this one itself, so it is never reported as ignored. */
const OWN_FLAG = "DFIntTaskSchedulerTargetFps";

function FlagTools({ flags, onReplace, disabled }) {
  const t = useText();
  const call = useCall(t);
  const [profiles, setProfiles] = useState({});
  const [sources, setSources] = useState([]);
  const [selected, setSelected] = useState("");
  const [naming, setNaming] = useState(null);
  const [allowed, setAllowed] = useState(undefined);
  const check = useCallback(async (refresh) => {
    setAllowed(undefined);
    setAllowed(await window.api.tools.getFlagAllowlist(refresh).catch(() => null));
  }, []);
  useEffect(() => {
    check(false);
    window.api.tools.getFlagProfiles().then(setProfiles, (error) => logger.warn("[Tools] Profiles unavailable:", error));
    window.api.tools.getFlagSources().then(setSources, (error) => logger.warn("[Tools] Flag sources unavailable:", error));
  }, [check]);
  const ignored = useMemo(() => {
    if (!allowed) return [];
    const names = new Set(allowed);
    return Object.keys(flags).filter((name) => name !== OWN_FLAG && !names.has(name));
  }, [allowed, flags]);
  const importFlags = async (source) => {
    const result = await call((api) => api.importFlags(source));
    if (!result) return;
    onReplace({ ...flags, ...result.flags });
    toast({ title: t("imported", { n: Object.keys(result.flags).length }) });
  };
  const saveProfile = async (event) => {
    event.preventDefault();
    const name = naming.trim();
    if (!name) return;
    const next = await call((api) => api.saveFlagProfile(name, flags));
    if (!next) return;
    setProfiles(next);
    setSelected(name);
    setNaming(null);
    toast({ title: t("profileSaved", { name }) });
  };
  const names = Object.keys(profiles);
  const count = Object.keys(flags).length;
  return h(
    "div",
    { className: "space-y-2" },
    h("p", { className: "text-space-11 text-xs uppercase tracking-wider" }, t("flagProfiles")),
    h(
      "div",
      { className: "flex flex-wrap items-center gap-2" },
      names.length > 0 && h(Picker, {
        label: t("profile"), value: selected, disabled, options: names.map((n) => [n, n]),
        onChange: (name) => {
          setSelected(name);
          onReplace({ ...profiles[name] });
          toast({ title: t("profileApplied") });
        }
      }),
      selected && small({
        variant: "ghost",
        onClick: async () => {
          const next = await call((api) => api.deleteFlagProfile(selected));
          if (next) {
            setProfiles(next);
            setSelected("");
          }
        }
      }, t("deleteProfile")),
      naming === null
        ? small({ disabled: disabled || count === 0, onClick: () => setNaming("") }, t("saveAs"))
        : h("form", { className: "flex items-center gap-2", onSubmit: saveProfile }, h(Input, { "aria-label": t("profileName"), autoFocus: true, className: "w-48", maxLength: 60, placeholder: t("profileName"), value: naming, onChange: (e) => setNaming(e.target.value) }), small({ type: "submit", disabled: !naming.trim() }, t("save")), small({ variant: "ghost", onClick: () => setNaming(null) }, t("cancel"))),
      sources.map((s) => small({ key: s.name, disabled, onClick: () => importFlags(s.name) }, t("importFrom", { name: s.name, n: s.count }))),
      small({ disabled, onClick: () => importFlags(null) }, t("importFile"))
    ),
    count > 0 && h(
      "div",
      { className: "flex items-center justify-between gap-3 rounded-md border border-space-a3 bg-space-2 p-3 text-sm" },
      h(
        "div",
        { className: "min-w-0" },
        h("p", { className: ignored.length > 0 ? "text-shinny-gold-11" : "text-space-11" }, allowed === undefined ? t("allChecking") : allowed === null ? t("allUnknown") : ignored.length > 0 ? t("allBad", { n: ignored.length }) : t("allOk")),
        ignored.length > 0 && h("p", { className: "truncate font-mono text-space-11 text-xs", title: ignored.join("\n") }, ignored.join(", "))
      ),
      allowed === null && small({ onClick: () => check(true) }, t("retry")),
      ignored.length > 0 && small({
        disabled,
        onClick: () => {
          const drop = new Set(ignored);
          onReplace(Object.fromEntries(Object.entries(flags).filter(([name]) => !drop.has(name))));
        }
      }, t("clean"))
    )
  );
}

export { FlagTools, RobloxSettings, ToolsSettings };
