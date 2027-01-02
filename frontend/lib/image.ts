import type { Area } from "react-easy-crop";

const PHOTO_SIZE = 512;
const JPEG_QUALITY = 0.9;

export async function decodeImage(file: File): Promise<HTMLImageElement> {
  const image = new Image();
  image.src = URL.createObjectURL(file);
  try {
    await image.decode();
    if (!image.naturalWidth || !image.naturalHeight) throw new Error("Image has no intrinsic size");
    return image;
  } catch (error) {
    URL.revokeObjectURL(image.src);
    throw error;
  }
}

export async function cropToJpeg(image: HTMLImageElement, area: Area): Promise<Blob> {
  const canvas = document.createElement("canvas");
  canvas.width = PHOTO_SIZE;
  canvas.height = PHOTO_SIZE;
  const context = canvas.getContext("2d");
  if (!context) throw new Error("Canvas is not supported");
  context.fillStyle = "white";
  context.fillRect(0, 0, PHOTO_SIZE, PHOTO_SIZE);
  context.imageSmoothingQuality = "high";
  context.drawImage(image, area.x, area.y, area.width, area.height, 0, 0, PHOTO_SIZE, PHOTO_SIZE);
  const blob = await new Promise<Blob | null>((resolve) => canvas.toBlob(resolve, "image/jpeg", JPEG_QUALITY));
  if (!blob) throw new Error("Failed to export image");
  return blob;
}
