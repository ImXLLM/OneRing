import type { Metadata, Viewport } from "next";
import { Geist_Mono, Inter, Newsreader, Vazirmatn } from "next/font/google";
import "./globals.css";
import { Toaster } from "@kian/ui";

const inter = Inter({
  variable: "--font-inter",
  subsets: ["latin"],
  display: "swap",
});

const geistMono = Geist_Mono({
  variable: "--font-geist-mono",
  subsets: ["latin"],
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
  title: "OneRing — Mini Web App",
  description: "OneRing Mini Web App with Neon Themes",
  applicationName: "OneRing Mini",
  icons: {
    icon: [
      { url: "/dragon-logo.png", sizes: "256x256", type: "image/png" },
      { url: "/dragon-logo-lg.png", sizes: "512x512", type: "image/png" },
    ],
    apple: "/dragon-logo.png",
  },
};

export const viewport: Viewport = {
  themeColor: "#1E1E1C",
  width: "device-width",
  initialScale: 1,
  viewportFit: "cover",
};

export default function RootLayout({
  children,
}: Readonly<{ children: React.ReactNode }>) {
  return (
    <html lang="en" dir="ltr" suppressHydrationWarning>
      <body
        className={`${inter.variable} ${geistMono.variable} ${newsreader.variable} ${vazirmatn.variable} antialiased bg-[#1E1E1C] text-[#ECEAE4] min-h-[100dvh] flex flex-col`}
      >
        {children}
        <Toaster />
      </body>
    </html>
  );
}
