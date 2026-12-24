// Places the approved dove on the black launcher tile.
package main

import (
	"flag"
	"image"
	"image/color"
	"image/png"
	"math"
	"os"
	"path/filepath"
)

func must(e error) {
	if e != nil {
		panic(e)
	}
}

func main() {
	source := flag.String("source", "../web/brand-dove-transparent.png", "Approved master")
	output := flag.String("out", "../artifacts/brand/launcher-tile.png", "Launcher composition")
	size := flag.Int("size", 1024, "Canvas side")
	// macOS draws application tiles on 824 of 1024 points; other systems fill the canvas.
	margin := flag.Float64("margin", 0, "Clear border as a fraction of the canvas")
	flag.Parse()
	if *size < 64 || *size > 2048 || *margin < 0 || *margin > .25 {
		panic("Invalid canvas")
	}
	f, e := os.Open(*source)
	must(e)
	src, e := png.Decode(f)
	f.Close()
	must(e)
	bounds := src.Bounds()
	dove := image.Rectangle{Min: bounds.Max, Max: bounds.Min}
	for y := bounds.Min.Y; y < bounds.Max.Y; y++ {
		for x := bounds.Min.X; x < bounds.Max.X; x++ {
			if _, _, _, a := src.At(x, y).RGBA(); a > 8192 {
				dove = dove.Union(image.Rect(x, y, x+1, y+1))
			}
		}
	}
	if dove.Empty() {
		panic("Empty approved asset")
	}
	n := float64(*size)
	half := n * (1 - 2**margin) / 2
	radius := half * 2 * .2237
	inside := func(x, y float64) bool {
		x, y = math.Abs(x), math.Abs(y)
		if x > half || y > half {
			return false
		}
		x, y = (x-half+radius)/radius, (y-half+radius)/radius
		return x <= 0 || y <= 0 || math.Pow(x, 2.4)+math.Pow(y, 2.4) <= 1
	}
	scale := half * 2 * .82 / float64(dove.Dx())
	cx, cy := float64(dove.Min.X+dove.Max.X)/2, float64(dove.Min.Y+dove.Max.Y)/2
	dst := image.NewNRGBA(image.Rect(0, 0, *size, *size))
	const steps = 4
	for y := 0; y < *size; y++ {
		for x := 0; x < *size; x++ {
			var r, g, b, covered uint64
			for i := 0; i < steps*steps; i++ {
				px := float64(x) + (float64(i%steps)+.5)/steps - n/2
				py := float64(y) + (float64(i/steps)+.5)/steps - n/2
				if !inside(px, py) {
					continue
				}
				covered++
				// Premultiplied colour over black is the colour itself.
				if at := image.Pt(int(math.Floor(px/scale+cx)), int(math.Floor(py/scale+cy))); at.In(bounds) {
					rr, gg, bb, _ := src.At(at.X, at.Y).RGBA()
					r, g, b = r+uint64(rr), g+uint64(gg), b+uint64(bb)
				}
			}
			if covered > 0 {
				mean := func(sum uint64) uint8 { return uint8(sum / covered / 257) }
				dst.SetNRGBA(x, y, color.NRGBA{R: mean(r), G: mean(g), B: mean(b), A: uint8(covered * 255 / (steps * steps))})
			}
		}
	}
	must(os.MkdirAll(filepath.Dir(*output), 0755))
	f, e = os.Create(*output)
	must(e)
	defer f.Close()
	must(png.Encode(f, dst))
}
