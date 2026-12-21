package main

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"net/http"
	"regexp"
	"runtime"
	"strings"
	"sync"
	"time"
)

const releasesAPI = "https://api.github.com/repos/quiro90/unicorn/releases"
const releaseFiles = "https://github.com/quiro90/unicorn/releases/download/"

var releaseTag = regexp.MustCompile(`^v?[0-9]+\.[0-9]+\.[0-9]+(-[a-zA-Z0-9][a-zA-Z0-9.-]*)?$`)
var releaseDigest = regexp.MustCompile(`^sha256:[0-9a-f]{64}$`)

type releaseAsset struct {
	Name   string
	Digest string
	Size   int64
}
type publishedRelease struct {
	Tag    string `json:"tag_name"`
	Draft  bool
	Assets []releaseAsset
}
type releaseOffer struct {
	tag, url string
	asset    releaseAsset
}
type managerUpdates struct {
	lookup    func() (releaseOffer, error)
	downloads func(environment) (string, error)
	once      sync.Once
	selected  releaseOffer
	prepared  string
	hash      string
	launched  bool
}

func (s *ManagerService) CheckRelease() string {
	s.updates.once.Do(func() {
		if !releaseTag.MatchString(version) || isForeign(s.env) || !installationComplete(s.env) {
			return
		}
		offer, err := s.updates.lookup()
		if err == nil {
			s.updates.selected = offer
		}
	})
	return s.updates.selected.tag
}

func newManagerUpdates() managerUpdates {
	return managerUpdates{lookup: func() (releaseOffer, error) {
		return findRelease(releasesAPI, releaseFiles, version, runtime.GOOS, runtime.GOARCH)
	}, downloads: downloadsDir}
}

func findRelease(api, files, current, platform, arch string) (releaseOffer, error) {
	releases, err := fetchReleases(api)
	if err != nil {
		return releaseOffer{}, err
	}
	return bestRelease(releases, files, current, platform, arch), nil
}

// fetchReleases lee todas las páginas: GitHub ordena por fecha y la versión más alta puede
// estar en cualquiera.
func fetchReleases(api string) ([]publishedRelease, error) {
	ctx, cancel := context.WithTimeout(context.Background(), 15*time.Second)
	defer cancel()
	var all []publishedRelease
	for page := 1; ; page++ {
		releases, more, err := fetchReleasePage(ctx, api, page)
		if err != nil {
			return nil, err
		}
		all = append(all, releases...)
		if !more {
			return all, nil
		}
	}
}

func fetchReleasePage(ctx context.Context, api string, page int) (releases []publishedRelease, more bool, err error) {
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, fmt.Sprintf("%s?per_page=100&page=%d", api, page), nil)
	if err != nil {
		return nil, false, err
	}
	resp, err := http.DefaultClient.Do(req)
	if err != nil {
		return nil, false, err
	}
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK {
		return nil, false, errors.New(resp.Status)
	}
	if err := json.NewDecoder(resp.Body).Decode(&releases); err != nil {
		return nil, false, err
	}
	return releases, strings.Contains(resp.Header.Get("Link"), `rel="next"`), nil
}

// bestRelease elige la versión numérica más alta, mayor que current, con un paquete usable
// para la plataforma.
func bestRelease(releases []publishedRelease, files, current, platform, arch string) releaseOffer {
	var best releaseOffer
	for _, r := range releases {
		if r.Draft || !releaseTag.MatchString(r.Tag) || compareVersions(r.Tag, current) <= 0 || !preferredTag(r.Tag, best.tag) {
			continue
		}
		name := releaseAssetName(r.Tag, platform, arch)
		if asset, ok := usableAsset(r.Assets, name); ok {
			best = releaseOffer{r.Tag, files + r.Tag + "/" + name, asset}
		}
	}
	return best
}

// preferredTag: con el mismo número gana la versión sin sufijo, así el resultado no depende
// del orden en que GitHub devuelve las releases.
func preferredTag(tag, best string) bool {
	if order := compareVersions(tag, best); order != 0 {
		return order > 0
	}
	return strings.Contains(best, "-") && !strings.Contains(tag, "-")
}

func releaseAssetName(tag, platform, arch string) string {
	ext := ".tar.gz"
	if platform == "windows" {
		ext = ".zip"
	}
	return "unicorn-" + tag + "-" + platform + "-" + arch + ext
}

// usableAsset exige tamaño y sha256: sin ellos no se puede verificar la descarga.
func usableAsset(assets []releaseAsset, name string) (releaseAsset, bool) {
	for _, a := range assets {
		if a.Name == name && a.Size > 0 && releaseDigest.MatchString(a.Digest) {
			return a, true
		}
	}
	return releaseAsset{}, false
}
