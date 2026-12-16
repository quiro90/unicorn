package main

func downloadsDir(env environment) (string, error) {
	return xdgUserDir(env.userHome, env.getenv, "XDG_DOWNLOAD_DIR", "Downloads"), nil
}
