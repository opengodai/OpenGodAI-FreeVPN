// Repositions the approved raster within the desktop launcher canvas.
package main

import (
	"flag"
	"image"
	"image/draw"
	"image/png"
	"os"
	"path/filepath"
)

func main() {
	source := flag.String("source", "../web/brand-dove-transparent.png", "Approved master")
	output := flag.String("out", "../artifacts/brand/launcher-dove.png", "Launcher composition")
	flag.Parse()
	f, e := os.Open(*source)
	if e != nil {
		panic(e)
	}
	src, e := png.Decode(f)
	f.Close()
	if e != nil {
		panic(e)
	}
	bounds := src.Bounds()
	shift := int(float64(bounds.Dy())*.045 + .5)
	for y := bounds.Min.Y; y < bounds.Min.Y+shift; y++ {
		for x := bounds.Min.X; x < bounds.Max.X; x++ {
			_, _, _, a := src.At(x, y).RGBA()
			if a > 8192 {
				panic("Launcher offset would clip a wing")
			}
		}
	}
	dst := image.NewNRGBA(image.Rect(0, 0, bounds.Dx(), bounds.Dy()))
	draw.Draw(dst, dst.Bounds(), src, image.Pt(bounds.Min.X, bounds.Min.Y+shift), draw.Src)
	if e = os.MkdirAll(filepath.Dir(*output), 0755); e != nil {
		panic(e)
	}
	f, e = os.Create(*output)
	if e != nil {
		panic(e)
	}
	defer f.Close()
	if e = png.Encode(f, dst); e != nil {
		panic(e)
	}
}
