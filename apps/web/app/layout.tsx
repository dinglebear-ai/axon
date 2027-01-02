import '../src/styles/styles.css';
import type { Metadata } from 'next';

export const metadata: Metadata = {
  metadataBase: new URL(process.env.NEXT_PUBLIC_AXON_PUBLIC_URL ?? 'http://localhost:3000'),
  title: 'Axon Admin',
  description: 'Axon setup and operations panel',
  icons: {
    icon: [
      { url: '/assets/brand/icon-32.png', sizes: '32x32', type: 'image/png' },
      { url: '/assets/brand/icon-192.png', sizes: '192x192', type: 'image/png' }
    ],
    apple: [{ url: '/assets/brand/icon-180.png', sizes: '180x180', type: 'image/png' }]
  },
  openGraph: {
    title: 'Axon Admin',
    description: 'Axon setup and operations panel',
    images: [{ url: '/assets/brand/social-preview.png', width: 1280, height: 640, alt: 'Axon' }]
  }
};

export default function RootLayout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="en" className="dark">
      <body>{children}</body>
    </html>
  );
}
