import type { Metadata, Viewport } from "next";
import { Geist_Mono, Inter, Newsreader, Vazirmatn } from "next/font/google";
import "./globals.css";
import { Toaster } from "@kian/ui";
import { SwRegister } from "@/components/kian/sw-register";

const geistMono = Geist_Mono({
  variable: "--font-geist-mono",
  subsets: ["latin"],
  display: "swap",
});

const inter = Inter({
  variable: "--font-inter",
  subsets: ["latin"],
  display: "swap",
});

const newsreader = Newsreader({
  variable: "--font-claude-serif",
  subsets: ["latin"],
  weight: ["400", "500"],
  display: "swap",
});

const vazirmatn = Vazirmatn({
  variable: "--font-vazirmatn",
  subsets: ["arabic", "latin"],
  display: "swap",
});

export const metadata: Metadata = {
  metadataBase: new URL(process.env.NEXT_PUBLIC_SITE_URL ?? "http://localhost:3000"),
  title: "OneRing",
  description: "OneRing — Conversational AI Workspace",
  manifest: "/manifest.webmanifest",
  applicationName: "OneRing",
  appleWebApp: {
    capable: true,
    statusBarStyle: "black-translucent",
    title: "OneRing",
  },
  icons: {
    icon: [
      { url: "/dragon-logo.png", sizes: "256x256", type: "image/png" },
      { url: "/dragon-logo-lg.png", sizes: "512x512", type: "image/png" },
    ],
    apple: "/dragon-logo.png",
  },
};

export const viewport: Viewport = {
  themeColor: "#262624",
  width: "device-width",
  initialScale: 1,
  viewportFit: "cover",
};

export default function RootLayout({
  children,
}: Readonly<{
  children: React.ReactNode;
}>) {
  return (
    <html lang="en" dir="ltr" suppressHydrationWarning>
      <body
        className={`${inter.variable} ${geistMono.variable} ${newsreader.variable} ${vazirmatn.variable} antialiased bg-[#262624] text-[#ECEAE4] min-h-screen flex flex-col`}
      >
        {children}
        <Toaster />
        <SwRegister />
      </body>
    </html>
  );
}
