// Packs the approved dove into Android's real mask viewport, on the black launcher tile.
package main

import (
	"flag"
	"fmt"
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
func write(path string, b []byte) {
	must(os.MkdirAll(filepath.Dir(path), 0755))
	must(os.WriteFile(path, b, 0644))
}
func save(path string, img image.Image) {
	must(os.MkdirAll(filepath.Dir(path), 0755))
	f, e := os.Create(path)
	must(e)
	defer f.Close()
	must(png.Encode(f, img))
}
func main() {
	source := flag.String("source", "../web/brand-dove-transparent.png", "Approved master")
	res := flag.String("res", "", "Host resources")
	notify := flag.String("notification-res", "", "Notification resources")
	flag.Parse()
	f, e := os.Open(*source)
	must(e)
	src, e := png.Decode(f)
	f.Close()
	must(e)
	b := src.Bounds()
	crop := image.Rectangle{Min: b.Max, Max: b.Min}
	for y := b.Min.Y; y < b.Max.Y; y++ {
		for x := b.Min.X; x < b.Max.X; x++ {
			_, _, _, a := src.At(x, y).RGBA()
			if a > 8192 {
				if x < crop.Min.X {
					crop.Min.X = x
				}
				if y < crop.Min.Y {
					crop.Min.Y = y
				}
				if x+1 > crop.Max.X {
					crop.Max.X = x + 1
				}
				if y+1 > crop.Max.Y {
					crop.Max.Y = y + 1
				}
			}
		}
	}
	if crop.Empty() {
		panic("Empty approved asset")
	}
	render := func(size, viewport int, mono, circular bool) *image.NRGBA {
		cx := float64(crop.Min.X+crop.Max.X) / 2
		cy := float64(crop.Min.Y) + float64(crop.Dy())*.46
		scale := float64(viewport) * .86 / float64(crop.Dx())
		if circular {
			maxRadius := 0.
			for y := crop.Min.Y; y < crop.Max.Y; y++ {
				for x := crop.Min.X; x < crop.Max.X; x++ {
					_, _, _, a := src.At(x, y).RGBA()
					if a > 8192 {
						maxRadius = math.Max(maxRadius, math.Hypot(float64(x)-cx, float64(y)-cy))
					}
				}
			}
			scale = math.Min(scale, float64(viewport)*.49/maxRadius)
		} else {
			cy = float64(crop.Min.Y+crop.Max.Y) / 2
		}
		dst := image.NewNRGBA(image.Rect(0, 0, size, size))
		for y := 0; y < size; y++ {
			for x := 0; x < size; x++ {
				var r, g, b, a uint64
				for sy := 0; sy < 4; sy++ {
					for sx := 0; sx < 4; sx++ {
						px := int(math.Floor((float64(x)+(float64(sx)+.5)/4-float64(size)/2)/scale + cx))
						py := int(math.Floor((float64(y)+(float64(sy)+.5)/4-float64(size)/2)/scale + cy))
						if image.Pt(px, py).In(src.Bounds()) {
							rr, gg, bb, aa := src.At(px, py).RGBA()
							r += uint64(rr)
							g += uint64(gg)
							b += uint64(bb)
							a += uint64(aa)
						}
					}
				}
				if a == 0 {
					continue
				}
				c := color.NRGBA{R: uint8(r * 255 / a), G: uint8(g * 255 / a), B: uint8(b * 255 / a), A: uint8(a / 16 / 257)}
				if mono {
					c.R = 255
					c.G = 255
					c.B = 255
				}
				dst.SetNRGBA(x, y, c)
			}
		}
		return dst
	}
	// The older square resources carry their own black disc.
	disc := func(dove *image.NRGBA) image.Image {
		size := dove.Bounds().Dx()
		dst := image.NewNRGBA(dove.Bounds())
		for y := 0; y < size; y++ {
			for x := 0; x < size; x++ {
				var covered int
				for i := 0; i < 16; i++ {
					dx, dy := float64(x)+(float64(i%4)+.5)/4-float64(size)/2, float64(y)+(float64(i/4)+.5)/4-float64(size)/2
					if math.Hypot(dx, dy) <= float64(size)/2 {
						covered++
					}
				}
				r, g, b, _ := dove.At(x, y).RGBA()
				dst.SetNRGBA(x, y, color.NRGBA{R: uint8(r / 257), G: uint8(g / 257), B: uint8(b / 257), A: uint8(covered * 255 / 16)})
			}
		}
		return dst
	}
	densities := []struct {
		name  string
		scale float64
	}{{"mdpi", 1}, {"hdpi", 1.5}, {"xhdpi", 2}, {"xxhdpi", 3}, {"xxxhdpi", 4}}
	if *res != "" {
		write(filepath.Join(*res, "values/dove_launcher.xml"), []byte(`<resources><color name="dove_launcher_surface">#000000</color></resources>`))
		night := filepath.Join(*res, "values-night/dove_launcher.xml")
		if e := os.Remove(night); e != nil && !os.IsNotExist(e) {
			panic(e)
		}
		for _, d := range densities {
			folder := filepath.Join(*res, "mipmap-"+d.name)
			legacy := disc(render(int(48*d.scale), int(48*d.scale), false, true))
			save(filepath.Join(folder, "ai_dove.png"), legacy)
			save(filepath.Join(folder, "ai_dove_round.png"), legacy)
			save(filepath.Join(folder, "ai_dove_foreground.png"), render(int(108*d.scale), int(72*d.scale), false, true))
			save(filepath.Join(folder, "ai_dove_monochrome.png"), render(int(108*d.scale), int(72*d.scale), true, true))
		}
		for _, level := range []int{26, 33} {
			mono := ""
			if level >= 33 {
				mono = `<monochrome android:drawable="@mipmap/ai_dove_monochrome"/>`
			}
			xml := fmt.Sprintf(`<?xml version="1.0" encoding="utf-8"?><adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android"><background android:drawable="@color/dove_launcher_surface"/><foreground android:drawable="@mipmap/ai_dove_foreground"/>%s</adaptive-icon>`, mono)
			for _, name := range []string{"ai_dove.xml", "ai_dove_round.xml"} {
				write(filepath.Join(*res, fmt.Sprintf("mipmap-anydpi-v%d", level), name), []byte(xml))
			}
		}
	}
	if *notify != "" {
		for _, d := range densities {
			save(filepath.Join(*notify, "drawable-"+d.name, "ic_vpn_status.png"), render(int(24*d.scale), int(24*d.scale), true, false))
		}
		old := filepath.Join(*notify, "drawable/ic_vpn_status.xml")
		if e := os.Remove(old); e != nil && !os.IsNotExist(e) {
			panic(e)
		}
	}
}
