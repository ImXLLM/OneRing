import type { NextConfig } from "next";

// KIAN REA gate (step 1): no browser source maps ever + hardened headers
const securityHeaders = [
  { key: "X-Content-Type-Options", value: "nosniff" },
  { key: "Referrer-Policy", value: "strict-origin-when-cross-origin" },
  { key: "Strict-Transport-Security", value: "max-age=63072000; includeSubDomains; preload" },
  { key: "Permissions-Policy", value: "camera=(), microphone=(self), geolocation=()" },
];

const nextConfig: NextConfig = {
  output: "standalone",
  // Workspace packages with raw TS sources — they must be transpiled
  transpilePackages: ["@kian/ui", "@kian/contracts"],
  // REA gate: javascript.source_maps / source_map_sources → never expose
  productionBrowserSourceMaps: false,
  poweredByHeader: false,
  typescript: {
    ignoreBuildErrors: true,
  },
  reactStrictMode: false,
  async headers() {
    return [{ source: "/(.*)", headers: securityHeaders }];
  },
  async rewrites() {
    const kernelUrl = (process.env.KIAN_KERNEL_URL || "").replace(/\/+$/, "");
    if (!kernelUrl) return [];
    return [
      { source: "/api/v1/:path*", destination: `${kernelUrl}/api/v1/:path*` },
    ];
  },
};

export default nextConfig;
