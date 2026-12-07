import React from 'react'

interface IconProps { size?: number }

/* ─── Rich Fluent Toolbar Icons ─── */


export const IconNew: React.FC<IconProps> = ({ size = 28 }) => (
  <svg width={size} height={size} viewBox="0 0 32 32" fill="none">
    <path d="M7 4h12l7 7v16a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2z" fill="url(#new_doc_grad)" stroke="#2563eb" strokeWidth="1.2"/>
    <path d="M19 4v7h7" fill="#bfdbfe" stroke="#2563eb" strokeWidth="1.2"/>
    <line x1="10" y1="12" x2="16" y2="12" stroke="#93c5fd" strokeWidth="1.5" strokeLinecap="round"/>
    <line x1="10" y1="16" x2="18" y2="16" stroke="#93c5fd" strokeWidth="1.5" strokeLinecap="round"/>
    <line x1="10" y1="20" x2="15" y2="20" stroke="#93c5fd" strokeWidth="1.5" strokeLinecap="round"/>
    <circle cx="23" cy="23" r="6.5" fill="url(#new_plus_grad)" stroke="#1d4ed8" strokeWidth="1"/>
    <path d="M23 19.5v7M19.5 23h7" stroke="#ffffff" strokeWidth="2" strokeLinecap="round"/>
    <defs>
      <linearGradient id="new_doc_grad" x1="5" y1="4" x2="26" y2="29" gradientUnits="userSpaceOnUse">
        <stop stopColor="#ffffff"/>
        <stop offset="1" stopColor="#dbeafe"/>
      </linearGradient>
      <linearGradient id="new_plus_grad" x1="17" y1="17" x2="29" y2="29" gradientUnits="userSpaceOnUse">
        <stop stopColor="#3b82f6"/>
        <stop offset="1" stopColor="#1d4ed8"/>
      </linearGradient>
    </defs>
  </svg>
)

export const IconOpen: React.FC<IconProps> = ({ size = 28 }) => (
  <svg width={size} height={size} viewBox="0 0 32 32" fill="none">
    <path d="M4 25V8a2 2 0 0 1 2-2h7l3 3h12a2 2 0 0 1 2 2v2" fill="url(#open_back_grad)" stroke="#d97706" strokeWidth="1.2"/>
    <path d="M4 25l3.2-12h21.6l-3.8 12H4z" fill="url(#open_front_grad)" stroke="#b45309" strokeWidth="1.2" strokeLinejoin="round"/>
    <defs>
      <linearGradient id="open_back_grad" x1="4" y1="6" x2="28" y2="13" gradientUnits="userSpaceOnUse">
        <stop stopColor="#fbbf24"/>
        <stop offset="1" stopColor="#f59e0b"/>
      </linearGradient>
      <linearGradient id="open_front_grad" x1="4" y1="13" x2="28" y2="25" gradientUnits="userSpaceOnUse">
        <stop stopColor="#fde047"/>
        <stop offset="1" stopColor="#f59e0b"/>
      </linearGradient>
    </defs>
  </svg>
)

export const IconAdd: React.FC<IconProps> = ({ size = 28 }) => (
  <svg width={size} height={size} viewBox="0 0 32 32" fill="none">
    <rect x="4" y="5" width="22" height="22" rx="3" fill="url(#add_box_grad)" stroke="#0284c7" strokeWidth="1.2"/>
    <circle cx="23" cy="23" r="6.5" fill="url(#add_plus_grad)" stroke="#0369a1" strokeWidth="1"/>
    <path d="M23 19.5v7M19.5 23h7" stroke="#ffffff" strokeWidth="2" strokeLinecap="round"/>
    <defs>
      <linearGradient id="add_box_grad" x1="4" y1="5" x2="26" y2="27" gradientUnits="userSpaceOnUse">
        <stop stopColor="#e0f2fe"/>
        <stop offset="1" stopColor="#bae6fd"/>
      </linearGradient>
      <linearGradient id="add_plus_grad" x1="17" y1="17" x2="29" y2="29" gradientUnits="userSpaceOnUse">
        <stop stopColor="#38bdf8"/>
        <stop offset="1" stopColor="#0284c7"/>
      </linearGradient>
    </defs>
  </svg>
)

export const IconExtract: React.FC<IconProps> = ({ size = 28 }) => (
  <svg width={size} height={size} viewBox="0 0 32 32" fill="none">
    <rect x="5" y="8" width="22" height="19" rx="3" fill="url(#ext_box_grad)" stroke="#059669" strokeWidth="1.2"/>
    <path d="M16 22V7m-5 5l5-5 5 5" stroke="#10b981" strokeWidth="3" strokeLinecap="round" strokeLinejoin="round"/>
    <defs>
      <linearGradient id="ext_box_grad" x1="5" y1="8" x2="27" y2="27" gradientUnits="userSpaceOnUse">
        <stop stopColor="#d1fae5"/>
        <stop offset="1" stopColor="#a7f3d0"/>
      </linearGradient>
    </defs>
  </svg>
)

export const IconLock: React.FC<IconProps> = ({ size = 28 }) => (
  <svg width={size} height={size} viewBox="0 0 32 32" fill="none">
    <path d="M16 3l11 4.5v9.5c0 8-7 13.5-11 15-4-1.5-11-7-11-15V7.5L16 3z" fill="url(#lock_shield_grad)" stroke="#1d4ed8" strokeWidth="1.2"/>
    <rect x="11.5" y="14" width="9" height="7" rx="1.5" fill="#ffffff" stroke="#cbd5e1" strokeWidth="0.8"/>
    <path d="M13.5 14v-2.5a2.5 2.5 0 0 1 5 0V14" stroke="#ffffff" strokeWidth="1.8" fill="none"/>
    <defs>
      <linearGradient id="lock_shield_grad" x1="5" y1="3" x2="27" y2="30" gradientUnits="userSpaceOnUse">
        <stop stopColor="#60a5fa"/>
        <stop offset="1" stopColor="#1d4ed8"/>
      </linearGradient>
    </defs>
  </svg>
)


export const IconDecrypt: React.FC<IconProps> = ({ size = 34 }) => (
  <svg width={size} height={size} viewBox="0 0 32 32" fill="none">
    <path d="M16 3l11 4.5v9.5c0 8-7 13.5-11 15-4-1.5-11-7-11-15V7.5L16 3z" fill="url(#decrypt_shield_grad)" stroke="#0284c7" strokeWidth="1.2"/>
    <rect x="11.5" y="15" width="9" height="7" rx="1.5" fill="#ffffff" stroke="#cbd5e1" strokeWidth="0.8"/>
    <path d="M13.5 15v-4a2.5 2.5 0 0 1 5 0v1" stroke="#ffffff" strokeWidth="1.8" strokeLinecap="round" fill="none"/>
    <defs>
      <linearGradient id="decrypt_shield_grad" x1="5" y1="3" x2="27" y2="30" gradientUnits="userSpaceOnUse">
        <stop stopColor="#38bdf8"/>
        <stop offset="1" stopColor="#0284c7"/>
      </linearGradient>
    </defs>
  </svg>
)

export const IconSfx: React.FC<IconProps> = ({ size = 34 }) => (
  <svg width={size} height={size} viewBox="0 0 32 32" fill="none">
    <rect x="4" y="6" width="24" height="20" rx="3" fill="url(#sfx_box_grad)" stroke="#d97706" strokeWidth="1.2"/>
    <path d="M4 12h24" stroke="#d97706" strokeWidth="1.2"/>
    <rect x="17" y="16" width="11" height="9" rx="1.5" fill="#2563eb" stroke="#1d4ed8" strokeWidth="1"/>
    <text x="22.5" y="23" fill="#ffffff" fontSize="6.5" fontWeight="900" textAnchor="middle" fontFamily="Segoe UI, sans-serif">EXE</text>
    <path d="M9 18l3 3m0 0l3-3m-3 3v-6" stroke="#b45309" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round"/>
    <defs>
      <linearGradient id="sfx_box_grad" x1="4" y1="6" x2="28" y2="26" gradientUnits="userSpaceOnUse">
        <stop stopColor="#fef3c7"/>
        <stop offset="1" stopColor="#fde047"/>
      </linearGradient>
    </defs>
  </svg>
)

export const IconCloudSync: React.FC<IconProps> = ({ size = 16 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <path d="M6.5 18a4.5 4.5 0 0 1-.5-8.97 6 6 0 0 1 11.47-1.74A4.5 4.5 0 0 1 18 18H6.5z" fill="#bae6fd" stroke="#0284c7" strokeWidth="1.2"/>
    <path d="M10 13l2-2m0 0l2 2m-2-2v6" stroke="#0369a1" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round"/>
  </svg>
)

export const IconShieldOk: React.FC<IconProps> = ({ size = 28 }) => (
  <svg width={size} height={size} viewBox="0 0 32 32" fill="none">
    <path d="M16 3l11 4.5v9.5c0 8-7 13.5-11 15-4-1.5-11-7-11-15V7.5L16 3z" fill="url(#verify_shield_grad)" stroke="#047857" strokeWidth="1.2"/>
    <path d="M11 16l3.5 3.5 7-7" stroke="#ffffff" strokeWidth="2.8" strokeLinecap="round" strokeLinejoin="round"/>
    <defs>
      <linearGradient id="verify_shield_grad" x1="5" y1="3" x2="27" y2="30" gradientUnits="userSpaceOnUse">
        <stop stopColor="#34d399"/>
        <stop offset="1" stopColor="#059669"/>
      </linearGradient>
    </defs>
  </svg>
)

export const IconSplit: React.FC<IconProps> = ({ size = 28 }) => (
  <svg width={size} height={size} viewBox="0 0 32 32" fill="none">
    <rect x="6" y="5" width="20" height="5.5" rx="1.5" fill="url(#split_grad1)" stroke="#0284c7" strokeWidth="1"/>
    <rect x="6" y="13" width="20" height="5.5" rx="1.5" fill="url(#split_grad2)" stroke="#0284c7" strokeWidth="1"/>
    <rect x="6" y="21" width="20" height="5.5" rx="1.5" fill="url(#split_grad3)" stroke="#0284c7" strokeWidth="1"/>
    <defs>
      <linearGradient id="split_grad1" x1="6" y1="5" x2="26" y2="10.5" gradientUnits="userSpaceOnUse">
        <stop stopColor="#7dd3fc"/>
        <stop offset="1" stopColor="#0284c7"/>
      </linearGradient>
      <linearGradient id="split_grad2" x1="6" y1="13" x2="26" y2="18.5" gradientUnits="userSpaceOnUse">
        <stop stopColor="#38bdf8"/>
        <stop offset="1" stopColor="#0369a1"/>
      </linearGradient>
      <linearGradient id="split_grad3" x1="6" y1="21" x2="26" y2="26.5" gradientUnits="userSpaceOnUse">
        <stop stopColor="#0284c7"/>
        <stop offset="1" stopColor="#075985"/>
      </linearGradient>
    </defs>
  </svg>
)

export const IconJoin: React.FC<IconProps> = ({ size = 28 }) => (
  <svg width={size} height={size} viewBox="0 0 32 32" fill="none">
    <path d="M6 19v-9a2 2 0 0 1 2-2h4a3 3 0 0 1 6 0h4a2 2 0 0 1 2 2v4a3 3 0 0 1 0 6v4a2 2 0 0 1-2 2h-4a3 3 0 0 0-6 0H8a2 2 0 0 1-2-2v-5z" fill="url(#join_puzzle_grad)" stroke="#1d4ed8" strokeWidth="1.2"/>
    <defs>
      <linearGradient id="join_puzzle_grad" x1="6" y1="6" x2="26" y2="28" gradientUnits="userSpaceOnUse">
        <stop stopColor="#60a5fa"/>
        <stop offset="1" stopColor="#1d4ed8"/>
      </linearGradient>
    </defs>
  </svg>
)

export const IconRepair: React.FC<IconProps> = ({ size = 28 }) => (
  <svg width={size} height={size} viewBox="0 0 32 32" fill="none">
    <path d="M8 24l9-9m3-3a4 4 0 0 0-4-4l-1 2 2 2 2-1a4 4 0 0 0 4 4l-2 1-2-2 1-1" stroke="#94a3b8" strokeWidth="3" strokeLinecap="round" strokeLinejoin="round"/>
    <path d="M24 24L15 15m-4-4l-3-3m0 0l-2 1 1 2 3 3" stroke="#f59e0b" strokeWidth="3" strokeLinecap="round" strokeLinejoin="round"/>
    <rect x="20" y="20" width="6" height="6" rx="1" fill="#f59e0b" transform="rotate(45 23 23)"/>
  </svg>
)

export const IconConvert: React.FC<IconProps> = ({ size = 20 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="#0284c7" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round">
    <path d="M21 12a9 9 0 0 0-9-9 9.75 9.75 0 0 0-6.74 2.74L3 8" />
    <path d="M3 3v5h5" />
    <path d="M3 12a9 9 0 0 0 9 9 9.75 9.75 0 0 0 6.74-2.74L21 16" />
    <path d="M16 21h5v-5" />
  </svg>
)

export const IconSpeed: React.FC<IconProps> = ({ size = 28 }) => (
  <svg width={size} height={size} viewBox="0 0 32 32" fill="none">
    <path d="M7 21 A 11 11 0 1 1 25 21" stroke="url(#speed_arc_grad)" strokeWidth="3.5" strokeLinecap="round"/>
    <line x1="16" y1="18" x2="22" y2="11" stroke="#dc2626" strokeWidth="2.5" strokeLinecap="round"/>
    <circle cx="16" cy="18" r="3" fill="#1e293b"/>
    <defs>
      <linearGradient id="speed_arc_grad" x1="7" y1="21" x2="25" y2="21" gradientUnits="userSpaceOnUse">
        <stop stopColor="#38bdf8"/>
        <stop offset="0.5" stopColor="#eab308"/>
        <stop offset="1" stopColor="#ef4444"/>
      </linearGradient>
    </defs>
  </svg>
)

export const IconChart: React.FC<IconProps> = ({ size = 28 }) => (
  <svg width={size} height={size} viewBox="0 0 32 32" fill="none">
    <rect x="5" y="18" width="5.5" height="10" rx="1.2" fill="url(#bar_grad1)" stroke="#0284c7" strokeWidth="1"/>
    <rect x="13.5" y="11" width="5.5" height="17" rx="1.2" fill="url(#bar_grad2)" stroke="#0369a1" strokeWidth="1"/>
    <rect x="22" y="5" width="5.5" height="23" rx="1.2" fill="url(#bar_grad3)" stroke="#1d4ed8" strokeWidth="1"/>
    <defs>
      <linearGradient id="bar_grad1" x1="5" y1="18" x2="10.5" y2="28" gradientUnits="userSpaceOnUse">
        <stop stopColor="#7dd3fc"/>
        <stop offset="1" stopColor="#0284c7"/>
      </linearGradient>
      <linearGradient id="bar_grad2" x1="13.5" y1="11" x2="19" y2="28" gradientUnits="userSpaceOnUse">
        <stop stopColor="#38bdf8"/>
        <stop offset="1" stopColor="#0369a1"/>
      </linearGradient>
      <linearGradient id="bar_grad3" x1="22" y1="5" x2="27.5" y2="28" gradientUnits="userSpaceOnUse">
        <stop stopColor="#3b82f6"/>
        <stop offset="1" stopColor="#1d4ed8"/>
      </linearGradient>
    </defs>
  </svg>
)

export const IconSettings: React.FC<IconProps> = ({ size = 28 }) => (
  <svg width={size} height={size} viewBox="0 0 32 32" fill="none">
    <path d="M16 5l1.5 2.5 3-.5 1 2.8 2.8 1-.5 3 2.5 1.5v3l-2.5 1.5.5 3-2.8 1-1 2.8-3-.5L16 27l-1.5-2.5-3 .5-1-2.8-2.8-1 .5-3L5.7 17.5v-3l2.5-1.5-.5-3 2.8-1 1-2.8 3 .5L16 5z" fill="url(#gear_grad)" stroke="#0284c7" strokeWidth="1"/>
    <circle cx="16" cy="16" r="4.5" fill="#ffffff" stroke="#0284c7" strokeWidth="1.2"/>
    <defs>
      <linearGradient id="gear_grad" x1="5" y1="5" x2="27" y2="27" gradientUnits="userSpaceOnUse">
        <stop stopColor="#38bdf8"/>
        <stop offset="1" stopColor="#0284c7"/>
      </linearGradient>
    </defs>
  </svg>
)

export const IconHelp: React.FC<IconProps> = ({ size = 28 }) => (
  <svg width={size} height={size} viewBox="0 0 32 32" fill="none">
    <circle cx="16" cy="16" r="12" fill="url(#help_grad)" stroke="#0369a1" strokeWidth="1.2"/>
    <text x="16" y="21" fill="#ffffff" fontSize="16" fontWeight="800" textAnchor="middle" fontFamily="Segoe UI, sans-serif">?</text>
    <defs>
      <linearGradient id="help_grad" x1="4" y1="4" x2="28" y2="28" gradientUnits="userSpaceOnUse">
        <stop stopColor="#38bdf8"/>
        <stop offset="1" stopColor="#0284c7"/>
      </linearGradient>
    </defs>
  </svg>
)

export const IconInfo: React.FC<IconProps> = ({ size = 28 }) => (
  <svg width={size} height={size} viewBox="0 0 32 32" fill="none">
    <circle cx="16" cy="16" r="12" fill="url(#info_grad)" stroke="#0369a1" strokeWidth="1.2"/>
    <text x="16" y="21.5" fill="#ffffff" fontSize="16" fontWeight="800" textAnchor="middle" fontFamily="Segoe UI, sans-serif">i</text>
    <defs>
      <linearGradient id="info_grad" x1="4" y1="4" x2="28" y2="28" gradientUnits="userSpaceOnUse">
        <stop stopColor="#38bdf8"/>
        <stop offset="1" stopColor="#0284c7"/>
      </linearGradient>
    </defs>
  </svg>
)

export const IconShred: React.FC<IconProps> = ({ size = 18 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="#ef4444" strokeWidth="1.8" strokeLinecap="round">
    <path d="M3 6h18M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2M6 10v10M10 10v10M14 10v10M18 10v10" />
  </svg>
)

/* ─── Navigation, Explorer & Row Icons ─── */

export const IconHome: React.FC<IconProps> = ({ size = 14 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <path d="M3 10.5L12 3l9 7.5V20a1 1 0 0 1-1 1h-5v-6h-6v6H4a1 1 0 0 1-1-1v-9.5z" fill="#092B63" stroke="#092B63" strokeWidth="1" strokeLinejoin="round" />
  </svg>
)

export const IconHealthCircleOk: React.FC<IconProps> = ({ size = 42 }) => (
  <svg width={size} height={size} viewBox="0 0 40 40" fill="none">
    <defs>
      <radialGradient id="greenCircleGrad" cx="35%" cy="35%" r="65%">
        <stop offset="0%" stopColor="#22c55e" />
        <stop offset="100%" stopColor="#15803d" />
      </radialGradient>
      <filter id="greenGlow" x="-20%" y="-20%" width="140%" height="140%">
        <feDropShadow dx="0" dy="2" stdDeviation="3" floodColor="#16a34a" floodOpacity="0.3" />
      </filter>
    </defs>
    <circle cx="20" cy="20" r="18" fill="url(#greenCircleGrad)" filter="url(#greenGlow)" />
    <path d="M12 20.5l5.5 5.5 11-11" stroke="#ffffff" strokeWidth="3.2" strokeLinecap="round" strokeLinejoin="round" />
  </svg>
)

export const IconHealthCircleWarn: React.FC<IconProps> = ({ size = 42 }) => (
  <svg width={size} height={size} viewBox="0 0 40 40" fill="none">
    <defs>
      <radialGradient id="warnCircleGrad" cx="35%" cy="35%" r="65%">
        <stop offset="0%" stopColor="#f59e0b" />
        <stop offset="100%" stopColor="#d97706" />
      </radialGradient>
      <filter id="warnGlow" x="-20%" y="-20%" width="140%" height="140%">
        <feDropShadow dx="0" dy="2" stdDeviation="3" floodColor="#d97706" floodOpacity="0.3" />
      </filter>
    </defs>
    <circle cx="20" cy="20" r="18" fill="url(#warnCircleGrad)" filter="url(#warnGlow)" />
    <path d="M20 12v10M20 26v2" stroke="#ffffff" strokeWidth="3.2" strokeLinecap="round" />
  </svg>
)

export const IconFolder: React.FC<IconProps> = ({ size = 18 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <defs>
      <linearGradient id="folderBackGrad" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0%" stopColor="#ffb300" />
        <stop offset="100%" stopColor="#ff8f00" />
      </linearGradient>
      <linearGradient id="folderFrontGrad" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0%" stopColor="#ffd54f" />
        <stop offset="100%" stopColor="#ffa000" />
      </linearGradient>
    </defs>
    <path d="M2.5 5.5A1.5 1.5 0 0 1 4 4h4.5l2 2H20a1.5 1.5 0 0 1 1.5 1.5v3h-19v-5z" fill="url(#folderBackGrad)" />
    <path d="M2 9.5h20l-1.8 10a1.5 1.5 0 0 1-1.5 1.3H5.3a1.5 1.5 0 0 1-1.5-1.3L2 9.5z" fill="url(#folderFrontGrad)" stroke="#e65100" strokeWidth="0.8" />
  </svg>
)

export const IconUp: React.FC<IconProps> = ({ size = 16 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <path d="M12 5v14M5 12l7-7 7 7" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round"/>
  </svg>
)

export const IconBack: React.FC<IconProps> = ({ size = 16 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <path d="M19 12H5M12 19l-7-7 7-7" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round"/>
  </svg>
)

export const IconSearch: React.FC<IconProps> = ({ size = 14 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <circle cx="11" cy="11" r="7" stroke="currentColor" strokeWidth="2"/>
    <path d="M21 21l-4.35-4.35" stroke="currentColor" strokeWidth="2" strokeLinecap="round"/>
  </svg>
)

export const IconClear: React.FC<IconProps> = ({ size = 14 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round">
    <path d="M18 6L6 18M6 6l12 12" />
  </svg>
)

export const IconCheck: React.FC<IconProps> = ({ size = 16 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.5" strokeLinecap="round" strokeLinejoin="round">
    <path d="M20 6L9 17l-5-5" />
  </svg>
)

export const IconX: React.FC<IconProps> = ({ size = 16 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round">
    <path d="M18 6L6 18M6 6l12 12" />
  </svg>
)

export const IconLoader: React.FC<IconProps> = ({ size = 16 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" className="spin">
    <path d="M21 12a9 9 0 1 1-6.219-8.56" />
  </svg>
)

export const IconEmptyFolder: React.FC<IconProps> = ({ size = 40 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1" strokeLinecap="round" strokeLinejoin="round" style={{ opacity: 0.35 }}>
    <path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z" />
  </svg>
)

export const IconSun: React.FC<IconProps> = ({ size = 16 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
    <circle cx="12" cy="12" r="5" />
    <path d="M12 1v2M12 21v2M4.22 4.22l1.42 1.42M18.36 18.36l1.42 1.42M1 12h2M21 12h2M4.22 19.78l1.42-1.42M18.36 5.64l1.42-1.42" />
  </svg>
)

export const IconMoon: React.FC<IconProps> = ({ size = 16 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
    <path d="M21 12.79A9 9 0 1 1 11.21 3 7 7 0 0 0 21 12.79z" />
  </svg>
)

export const IconSortAsc: React.FC<IconProps> = ({ size = 10 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.5" strokeLinecap="round">
    <path d="M12 19V5M5 12l7-7 7 7" />
  </svg>
)

export const IconSortDesc: React.FC<IconProps> = ({ size = 10 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.5" strokeLinecap="round">
    <path d="M12 5v14M5 12l7 7 7-7" />
  </svg>
)

export const IconBookmark: React.FC<IconProps> = ({ size = 14 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8">
    <path d="M19 21l-7-5-7 5V5a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2z" />
  </svg>
)

export const IconDuplicate: React.FC<IconProps> = ({ size = 14 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8">
    <rect x="9" y="9" width="13" height="13" rx="2" />
    <path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1" />
  </svg>
)

export const IconRefresh: React.FC<IconProps> = ({ size = 16 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round">
    <path d="M21 2v6h-6" />
    <path d="M3 12a9 9 0 0 1 15-6.7L21 8" />
    <path d="M3 22v-6h6" />
    <path d="M21 12a9 9 0 0 1-15 6.7L3 16" />
  </svg>
)

export const IconGrid: React.FC<IconProps> = ({ size = 16 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round">
    <rect x="3" y="3" width="7" height="7" />
    <rect x="14" y="3" width="7" height="7" />
    <rect x="14" y="14" width="7" height="7" />
    <rect x="3" y="14" width="7" height="7" />
  </svg>
)

export const IconList: React.FC<IconProps> = ({ size = 16 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round">
    <line x1="8" y1="6" x2="21" y2="6" />
    <line x1="8" y1="12" x2="21" y2="12" />
    <line x1="8" y1="18" x2="21" y2="18" />
    <line x1="3" y1="6" x2="3.01" y2="6" strokeWidth="3" />
    <line x1="3" y1="12" x2="3.01" y2="12" strokeWidth="3" />
    <line x1="3" y1="18" x2="3.01" y2="18" strokeWidth="3" />
  </svg>
)

export const IconFunnel: React.FC<IconProps> = ({ size = 15 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round">
    <polygon points="22 3 2 3 10 12.46 10 19 14 21 14 12.46 22 3" />
  </svg>
)

export const IconRename: React.FC<IconProps> = ({ size = 16 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round">
    <path d="M17 3a2.828 2.828 0 1 1 4 4L7.5 20.5 2 22l1.5-5.5L17 3z" />
  </svg>
)

export const IconTrash: React.FC<IconProps> = ({ size = 16 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round">
    <polyline points="3 6 5 6 21 6" />
    <path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2" />
  </svg>
)

/* ─── File Types (Rich 3D style) ─── */

export const IconDzip: React.FC<IconProps> = ({ size = 18 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <defs>
      <linearGradient id="dzipCubeGrad" x1="0" y1="0" x2="1" y2="1">
        <stop offset="0%" stopColor="#1e88e5" />
        <stop offset="100%" stopColor="#0d47a1" />
      </linearGradient>
      <linearGradient id="dzipShieldGrad" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0%" stopColor="#ffd54f" />
        <stop offset="100%" stopColor="#ff8f00" />
      </linearGradient>
    </defs>
    <rect x="2" y="2" width="20" height="20" rx="4" fill="url(#dzipCubeGrad)" stroke="#1565c0" strokeWidth="1" />
    <text x="6" y="16.5" fill="#ffffff" fontSize="13" fontWeight="900" fontFamily="Segoe UI, sans-serif">D</text>
    <rect x="14" y="13.5" width="8.5" height="7.5" rx="1.8" fill="url(#dzipShieldGrad)" stroke="#b26a00" strokeWidth="0.8" />
    <path d="M16 13.5v-2a2.2 2.2 0 0 1 4.5 0v2" stroke="#b26a00" strokeWidth="1.2" fill="none" strokeLinecap="round" />
    <circle cx="18.25" cy="17" r="1" fill="#4e342e" />
  </svg>
)

export const IconZip: React.FC<IconProps> = ({ size = 18 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <path d="M6 3h8l5 5v12a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1z" fill="#fef3c7" stroke="#d97706" strokeWidth="1.2"/>
    <rect x="10" y="5" width="4" height="14" fill="#fbbf24"/>
    <line x1="12" y1="5" x2="12" y2="19" stroke="#b45309" strokeDasharray="2 2" strokeWidth="1.5"/>
  </svg>
)

export const IconSevenZ: React.FC<IconProps> = ({ size = 18 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <rect x="3" y="3" width="18" height="18" rx="3" fill="#8b5cf6" fillOpacity="0.2" stroke="#7c3aed" strokeWidth="1.5"/>
    <text x="7" y="16" fill="#7c3aed" fontSize="11" fontWeight="800" fontFamily="sans-serif">7z</text>
  </svg>
)

export const IconRar: React.FC<IconProps> = ({ size = 18 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <rect x="3" y="4" width="18" height="16" rx="2" fill="#84cc16" fillOpacity="0.25" stroke="#65a30d" strokeWidth="1.5"/>
    <text x="5.5" y="15" fill="#4d7c0f" fontSize="9" fontWeight="800" fontFamily="sans-serif">RAR</text>
  </svg>
)

export const IconTar: React.FC<IconProps> = ({ size = 18 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <rect x="3" y="4" width="18" height="16" rx="2" fill="#f97316" fillOpacity="0.2" stroke="#ea580c" strokeWidth="1.5"/>
    <text x="5.5" y="15" fill="#c2410c" fontSize="9" fontWeight="800" fontFamily="sans-serif">TAR</text>
  </svg>
)

export const IconDisc: React.FC<IconProps> = ({ size = 18 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="#64748b" strokeWidth="1.5">
    <circle cx="12" cy="12" r="9" fill="#f1f5f9"/>
    <circle cx="12" cy="12" r="3" fill="#cbd5e1"/>
  </svg>
)

export const IconPackage: React.FC<IconProps> = ({ size = 18 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="#059669" strokeWidth="1.5">
    <path d="M16.5 9.4L7.55 4.24a1.78 1.78 0 0 0-1.8 0L2.8 5.94a1.8 1.8 0 0 0-.9 1.56v7a1.8 1.8 0 0 0 .9 1.56l2.95 1.7a1.78 1.78 0 0 0 1.8 0l8.95-5.16a1.8 1.8 0 0 0 .9-1.56v-7a1.8 1.8 0 0 0-.9-1.56z" fill="#ecfdf5"/>
    <path d="M2.3 6.8l9.7 5.6 9.7-5.6M12 12.4v9.6" />
  </svg>
)

export const IconCompressed: React.FC<IconProps> = ({ size = 18 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="#0284c7" strokeWidth="1.5">
    <rect x="4" y="3" width="16" height="18" rx="2" fill="#f0f9ff"/>
    <path d="M9 10h6M9 14h6" />
  </svg>
)

export const IconFileGeneric: React.FC<IconProps> = ({ size = 18 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <defs>
      <linearGradient id="docGrad" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0%" stopColor="#ffffff" />
        <stop offset="100%" stopColor="#f1f5f9" />
      </linearGradient>
    </defs>
    <path d="M5 2.5h9l5.5 5.5v12.5a1.5 1.5 0 0 1-1.5 1.5H5a1.5 1.5 0 0 1-1.5-1.5V4a1.5 1.5 0 0 1 1.5-1.5z" fill="url(#docGrad)" stroke="#94a3b8" strokeWidth="1.2" />
    <path d="M14 2.5v5.5h5.5" fill="#e2e8f0" stroke="#94a3b8" strokeWidth="1.2" />
    <line x1="7.5" y1="12" x2="16.5" y2="12" stroke="#64748b" strokeWidth="1.4" strokeLinecap="round" />
    <line x1="7.5" y1="15.5" x2="16.5" y2="15.5" stroke="#64748b" strokeWidth="1.4" strokeLinecap="round" />
    <line x1="7.5" y1="19" x2="13" y2="19" stroke="#64748b" strokeWidth="1.4" strokeLinecap="round" />
  </svg>
)

export const FileRowIcon: React.FC<{ name: string; isDir: boolean; size?: number }> = ({ name, isDir, size = 18 }) => {
  if (isDir) return <IconFolder size={size} />
  const lower = name.toLowerCase()
  if (lower.endsWith('.dzip')) return <IconDzip size={size} />
  if (lower.endsWith('.zip') || lower.endsWith('.jar') || lower.endsWith('.apk') || lower.endsWith('.epub') || lower.endsWith('.cbz') || lower.endsWith('.xpi') || lower.endsWith('.whl') || lower.endsWith('.nupkg') || lower.endsWith('.vsix')) return <IconZip size={size} />
  if (lower.endsWith('.7z') || lower.endsWith('.cb7')) return <IconSevenZ size={size} />
  if (lower.endsWith('.rar') || lower.endsWith('.cbr')) return <IconRar size={size} />
  if (lower.endsWith('.tar') || lower.endsWith('.tgz') || lower.endsWith('.tbz2') || lower.endsWith('.txz') || lower.endsWith('.tbr') || lower.endsWith('.tzst') || lower.endsWith('.cbt') ||
      lower.endsWith('.tar.gz') || lower.endsWith('.tar.bz2') || lower.endsWith('.tar.xz') || lower.endsWith('.tar.br') || lower.endsWith('.tar.zst') || lower.endsWith('.tar.lz4')) return <IconTar size={size} />
  if (lower.endsWith('.iso') || lower.endsWith('.dmg') || lower.endsWith('.squashfs') || lower.endsWith('.sqfs') || lower.endsWith('.snap')) return <IconDisc size={size} />
  if (lower.endsWith('.deb') || lower.endsWith('.ar') || lower.endsWith('.a') || lower.endsWith('.cpio')) return <IconPackage size={size} />
  if (lower.endsWith('.cab') || lower.endsWith('.gz') || lower.endsWith('.bz2') || lower.endsWith('.xz') || lower.endsWith('.br') || lower.endsWith('.zst') || lower.endsWith('.lz4')) return <IconCompressed size={size} />
  if (lower.endsWith('.png') || lower.endsWith('.jpg') || lower.endsWith('.jpeg') || lower.endsWith('.webp') || lower.endsWith('.gif') || lower.endsWith('.svg')) return <IconSidebarPictures size={size} />
  if (lower.endsWith('.mp3') || lower.endsWith('.wav') || lower.endsWith('.flac') || lower.endsWith('.m4a') || lower.endsWith('.aac')) return <IconSidebarMusic size={size} />
  if (lower.endsWith('.mp4') || lower.endsWith('.mkv') || lower.endsWith('.avi') || lower.endsWith('.mov')) return <IconSidebarVideos size={size} />
  if (lower.endsWith('.pdf') || lower.endsWith('.doc') || lower.endsWith('.docx') || lower.endsWith('.txt') || lower.endsWith('.rtf') || lower.endsWith('.md')) return <IconSidebarDocuments size={size} />
  return <IconFileGeneric size={size} />
}


export const IconCpu: React.FC<IconProps> = ({ size = 16 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round">
    <rect x="4" y="4" width="16" height="16" rx="2" />
    <rect x="9" y="9" width="6" height="6" />
    <path d="M9 1v3M15 1v3M9 20v3M15 20v3M20 9h3M20 14h3M1 9h3M1 14h3" />
  </svg>
)

export const IconVolume: React.FC<IconProps> = ({ size = 14 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round">
    <rect x="2" y="4" width="20" height="16" rx="2" />
    <line x1="6" y1="4" x2="6" y2="20" />
    <line x1="10" y1="4" x2="10" y2="20" />
  </svg>
)

export const IconGlobe: React.FC<IconProps> = ({ size = 16 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round">
    <circle cx="12" cy="12" r="10" />
    <line x1="2" y1="12" x2="22" y2="12" />
    <path d="M12 2a15.3 15.3 0 0 1 4 10 15.3 15.3 0 0 1-4 10 15.3 15.3 0 0 1-4-10 15.3 15.3 0 0 1 4-10z" />
  </svg>
)

export const IconWarningRisk: React.FC<IconProps> = ({ size = 16 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="#ef4444" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
    <path d="M10.29 3.86L1.82 18a2 2 0 0 0 1.71 3h16.94a2 2 0 0 0 1.71-3L13.71 3.86a2 2 0 0 0-3.42 0z" />
    <line x1="12" y1="9" x2="12" y2="13" />
    <line x1="12" y1="17" x2="12.01" y2="17" />
  </svg>
)


/* ─── High-Fidelity Fluent 3D Sidebar Icons matching ChatGPT Mockup ─── */
export const IconSidebarDesktop: React.FC<IconProps> = ({ size = 18 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <defs>
      <linearGradient id="sbDeskGrad" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0%" stopColor="#1e88e5" />
        <stop offset="100%" stopColor="#0d47a1" />
      </linearGradient>
      <linearGradient id="sbDeskScreen" x1="0" y1="0" x2="1" y2="1">
        <stop offset="0%" stopColor="#64b5f6" />
        <stop offset="100%" stopColor="#1976d2" />
      </linearGradient>
    </defs>
    <rect x="2" y="2" width="20" height="15" rx="2.5" fill="url(#sbDeskGrad)" />
    <rect x="3.5" y="3.5" width="17" height="11" rx="1.5" fill="url(#sbDeskScreen)" />
    <path d="M10 17v4M7 21h10" stroke="#1565c0" strokeWidth="2.2" strokeLinecap="round" />
    <circle cx="12" cy="19.5" r="0.75" fill="#90caf9" />
  </svg>
)

export const IconSidebarDownloads: React.FC<IconProps> = ({ size = 18 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <defs>
      <linearGradient id="sbDlGrad" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0%" stopColor="#29b6f6" />
        <stop offset="100%" stopColor="#0277bd" />
      </linearGradient>
    </defs>
    <rect x="3" y="16" width="18" height="6" rx="2" fill="#e1f5fe" stroke="#0288d1" strokeWidth="1.5" />
    <path d="M7 16h10" stroke="#b3e5fc" strokeWidth="1.5" />
    <path d="M12 2v10m0 0l-4-4m4 4l4-4" stroke="url(#sbDlGrad)" strokeWidth="2.5" strokeLinecap="round" strokeLinejoin="round" />
  </svg>
)

export const IconSidebarDocuments: React.FC<IconProps> = ({ size = 18 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <defs>
      <linearGradient id="sbDocGrad" x1="0" y1="0" x2="1" y2="1">
        <stop offset="0%" stopColor="#e3f2fd" />
        <stop offset="100%" stopColor="#bbdefb" />
      </linearGradient>
    </defs>
    <path d="M5 2h10l5 5v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2z" fill="url(#sbDocGrad)" stroke="#1976d2" strokeWidth="1.4" />
    <path d="M15 2v5h5" fill="#90caf9" stroke="#1976d2" strokeWidth="1.4" />
    <line x1="7" y1="11" x2="15" y2="11" stroke="#1565c0" strokeWidth="1.6" strokeLinecap="round" />
    <line x1="7" y1="15" x2="17" y2="15" stroke="#1565c0" strokeWidth="1.6" strokeLinecap="round" />
    <line x1="7" y1="19" x2="13" y2="19" stroke="#1565c0" strokeWidth="1.6" strokeLinecap="round" />
  </svg>
)

export const IconSidebarPictures: React.FC<IconProps> = ({ size = 18 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <defs>
      <linearGradient id="sbPicSky" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0%" stopColor="#64b5f6" />
        <stop offset="100%" stopColor="#bbdefb" />
      </linearGradient>
    </defs>
    <rect x="2" y="3" width="20" height="18" rx="3" fill="url(#sbPicSky)" stroke="#1976d2" strokeWidth="1.4" />
    <circle cx="8" cy="8.5" r="2.2" fill="#fbc02d" />
    <path d="M3 18l5.5-5.5 4.5 4.5 3-3 5 5v1a2 2 0 0 1-2 2H4a2 2 0 0 1-1-1v-3z" fill="#43a047" stroke="#2e7d32" strokeWidth="1" />
  </svg>
)

export const IconSidebarMusic: React.FC<IconProps> = ({ size = 18 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <defs>
      <linearGradient id="sbMusGrad" x1="0" y1="0" x2="1" y2="1">
        <stop offset="0%" stopColor="#ff1744" />
        <stop offset="100%" stopColor="#c51162" />
      </linearGradient>
    </defs>
    <ellipse cx="6.5" cy="17.5" rx="3.5" ry="2.8" fill="url(#sbMusGrad)" />
    <ellipse cx="17.5" cy="14.5" rx="3.5" ry="2.8" fill="url(#sbMusGrad)" />
    <path d="M10 17.5V6l11-3v11.5" stroke="url(#sbMusGrad)" strokeWidth="2.4" strokeLinecap="round" strokeLinejoin="round" />
    <path d="M10 6l11-3" stroke="url(#sbMusGrad)" strokeWidth="3" strokeLinecap="round" />
  </svg>
)

export const IconSidebarVideos: React.FC<IconProps> = ({ size = 18 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <defs>
      <linearGradient id="sbVidGrad" x1="0" y1="0" x2="1" y2="1">
        <stop offset="0%" stopColor="#7c4dff" />
        <stop offset="100%" stopColor="#512da8" />
      </linearGradient>
    </defs>
    <rect x="2" y="4" width="20" height="16" rx="3.5" fill="url(#sbVidGrad)" stroke="#4527a0" strokeWidth="1.2" />
    <polygon points="10,8.5 16.5,12 10,15.5" fill="#ffffff" />
  </svg>
)

export const IconSidebarClock: React.FC<IconProps> = ({ size = 18 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <defs>
      <linearGradient id="sbClkGrad" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0%" stopColor="#fff8e1" />
        <stop offset="100%" stopColor="#ffe082" />
      </linearGradient>
    </defs>
    <circle cx="12" cy="12" r="9.5" fill="url(#sbClkGrad)" stroke="#ffa000" strokeWidth="1.8" />
    <path d="M12 6.5v5.5l3.8 2.5" stroke="#e65100" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round" />
    <circle cx="12" cy="12" r="1.5" fill="#e65100" />
  </svg>
)

export const IconSidebarStar: React.FC<IconProps> = ({ size = 18 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <defs>
      <linearGradient id="sbStarGrad" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0%" stopColor="#ffea00" />
        <stop offset="100%" stopColor="#ff8f00" />
      </linearGradient>
    </defs>
    <polygon points="12,1.8 15.3,8.5 22.7,9.6 17.3,14.8 18.6,22.2 12,18.7 5.4,22.2 6.7,14.8 1.3,9.6 8.7,8.5" fill="url(#sbStarGrad)" stroke="#ff6f00" strokeWidth="1.2" strokeLinejoin="round" />
  </svg>
)

export const IconSidebarVault: React.FC<IconProps> = ({ size = 18 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <defs>
      <linearGradient id="sbVaultBody" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0%" stopColor="#ffd54f" />
        <stop offset="100%" stopColor="#ff8f00" />
      </linearGradient>
      <linearGradient id="sbVaultShackle" x1="0" y1="0" x2="1" y2="1">
        <stop offset="0%" stopColor="#cfd8dc" />
        <stop offset="100%" stopColor="#90a4ae" />
      </linearGradient>
    </defs>
    <rect x="4" y="9.5" width="16" height="12.5" rx="3" fill="url(#sbVaultBody)" stroke="#e65100" strokeWidth="1.2" />
    <path d="M7.5 9.5V6.5a4.5 4.5 0 0 1 9 0v3" stroke="url(#sbVaultShackle)" strokeWidth="2.8" strokeLinecap="round" />
    <circle cx="12" cy="15" r="1.8" fill="#4e342e" />
    <path d="M12 16.5v2.5" stroke="#4e342e" strokeWidth="1.8" strokeLinecap="round" />
  </svg>
)

export const IconSidebarDisk: React.FC<IconProps> = ({ size = 18 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <defs>
      <linearGradient id="sbDiskBody" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0%" stopColor="#f5f5f5" />
        <stop offset="100%" stopColor="#cfd8dc" />
      </linearGradient>
    </defs>
    <rect x="2.5" y="6" width="19" height="13" rx="2.5" fill="url(#sbDiskBody)" stroke="#78909c" strokeWidth="1.3" />
    <rect x="4" y="14" width="16" height="3" rx="1" fill="#0288d1" />
    <circle cx="17.5" cy="10" r="1.2" fill="#00e676" />
    <circle cx="14" cy="10" r="1.2" fill="#29b6f6" />
    <line x1="5" y1="10" x2="9" y2="10" stroke="#90a4ae" strokeWidth="1.5" strokeLinecap="round" />
  </svg>
)

export const IconSidebarUsb: React.FC<IconProps> = ({ size = 18 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <defs>
      <linearGradient id="sbUsbBody" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0%" stopColor="#66bb6a" />
        <stop offset="100%" stopColor="#2e7d32" />
      </linearGradient>
    </defs>
    <rect x="7" y="10" width="10" height="12" rx="2" fill="url(#sbUsbBody)" stroke="#1b5e20" strokeWidth="1.2" />
    <rect x="9" y="3" width="6" height="7" rx="1" fill="#e0e0e0" stroke="#757575" strokeWidth="1" />
    <rect x="10.2" y="5" width="1.2" height="2" fill="#424242" />
    <rect x="12.6" y="5" width="1.2" height="2" fill="#424242" />
    <circle cx="12" cy="16" r="1.4" fill="#ffffff" />
  </svg>
)

export const IconSidebarNetwork: React.FC<IconProps> = ({ size = 18 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <defs>
      <linearGradient id="sbNetGrad" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0%" stopColor="#42a5f5" />
        <stop offset="100%" stopColor="#1565c0" />
      </linearGradient>
    </defs>
    <path d="M19.35 10.04C18.67 6.59 15.64 4 12 4 9.11 4 6.6 5.64 5.35 8.04 2.34 8.36 0 10.91 0 14c0 3.31 2.69 6 6 6h13c2.76 0 5-2.24 5-5 0-2.64-2.05-4.78-4.65-4.96z" fill="url(#sbNetGrad)" />
  </svg>
)
