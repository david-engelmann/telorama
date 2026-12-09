import type { Metadata } from "next";
import "./globals.css";

export const metadata: Metadata = {
  metadataBase: new URL("https://david-engelmann.github.io/telorama/viewer/"),
  title: "telorama · verdict studio",
  description:
    "Interactive verdict viewer over one recorded run of the telorama investigation layer, rendered deterministically in light and dark themes.",
  openGraph: {
    type: "website",
    title: "telorama · verdict studio",
    description:
      "Interactive verdict viewer over one recorded run of the telorama investigation layer, rendered deterministically in light and dark themes.",
    url: "https://david-engelmann.github.io/telorama/viewer/",
    images: [
      {
        url: "https://david-engelmann.github.io/telorama/social-card.png",
        width: 1280,
        height: 640,
        alt: "telorama Verdict Studio",
      },
    ],
  },
  twitter: {
    card: "summary_large_image",
    title: "telorama · verdict studio",
    description:
      "Interactive verdict viewer over one recorded run of the telorama investigation layer, rendered deterministically in light and dark themes.",
    images: ["https://david-engelmann.github.io/telorama/social-card.png"],
  },
};

export default function RootLayout({
  children,
}: {
  children: React.ReactNode;
}) {
  return (
    <html lang="en">
      <body>{children}</body>
    </html>
  );
}
