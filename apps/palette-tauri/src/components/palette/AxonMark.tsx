export function AxonMark({ size = 24 }: { size?: number }) {
  return (
    <svg className="axon-mark" width={size} height={size} viewBox="0 0 64 64" fill="none" aria-hidden="true">
      <rect width="64" height="64" rx="14" fill="#0f2a3d" />
      <g strokeWidth="10" strokeLinecap="round" strokeLinejoin="round">
        <path d="M14 14c0 9 2.500 14 6.500 18.500M50 14c0 9-2.500 14-6.500 18.500" stroke="#eaf6fc" />
        <path d="M32 14v12" stroke="#29b6f6" />
      </g>
      <circle cx="32" cy="47" r="7.5" fill="#f9a8c4" />
    </svg>
  );
}
