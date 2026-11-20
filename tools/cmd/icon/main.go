// Derives the tray alpha mask from the user's approved nine-tail dove master.
package main

import (
	"flag"
	"image"
	"image/color"
	"image/png"
	"os"
	"path/filepath"
)

func main() {
	source := flag.String("source", "../web/brand-dove-transparent.png", "Approved transparent PNG")
	out := flag.String("out", "../src-tauri/icons/tray.png", "PNG destination")
	size := flag.Int("size", 44, "Image size")
	template := flag.Bool("template", true, "Monochrome template")
	flag.Parse()
	if !*template || *size < 16 || *size > 2048 {
		panic("Invalid template options")
	}
	f, err := os.Open(*source)
	if err != nil {
		panic(err)
	}
	src, err := png.Decode(f)
	f.Close()
	if err != nil {
		panic(err)
	}
	b := src.Bounds()
	result := image.NewNRGBA(image.Rect(0, 0, *size, *size))
	for y := 0; y < *size; y++ {
		for x := 0; x < *size; x++ {
			x0, x1 := x*b.Dx() / *size, (x+1)*b.Dx() / *size
			y0, y1 := y*b.Dy() / *size, (y+1)*b.Dy() / *size
			if x1 <= x0 {
				x1 = x0 + 1
			}
			if y1 <= y0 {
				y1 = y0 + 1
			}
			var sum, count uint64
			for sy := y0; sy < y1; sy++ {
				for sx := x0; sx < x1; sx++ {
					_, _, _, a := src.At(b.Min.X+sx, b.Min.Y+sy).RGBA()
					sum += uint64(a)
					count++
				}
			}
			result.SetNRGBA(x, y, color.NRGBA{R: 255, G: 255, B: 255, A: uint8(sum / count / 257)})
		}
	}
	if err = os.MkdirAll(filepath.Dir(*out), 0755); err != nil {
		panic(err)
	}
	dest, err := os.Create(*out)
	if err != nil {
		panic(err)
	}
	defer dest.Close()
	if err = png.Encode(dest, result); err != nil {
		panic(err)
	}
}
