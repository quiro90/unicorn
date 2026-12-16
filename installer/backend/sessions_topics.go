package main

import (
	"encoding/json"
	"errors"
	"fmt"
)

// Lo guardado por la memoria de sesiones, como lo ve y corrige la ventana: temas por proyecto,
// sus notas y líneas, y la exclusión de proyectos. Todo pasa por `unicorn memory sessions-…`;
// el Manager no abre la base.

// SessionsTopicInfo es un tema en la lista (store.rs TopicInfo).
type SessionsTopicInfo struct {
	ID      int64    `json:"id"`
	Title   string   `json:"title"`
	Tags    []string `json:"tags"`
	Notes   int64    `json:"notes"`
	Updated string   `json:"updated"`
}

type SessionsListing struct {
	Total  int64               `json:"total"`
	Topics []SessionsTopicInfo `json:"topics"`
}

// SessionsTopicView es un tema con sus notas (topics.rs TopicView).
type SessionsTopicView struct {
	ID    int64          `json:"id"`
	Title string         `json:"title"`
	Tags  []string       `json:"tags"`
	Notes []SessionsNote `json:"notes"`
}

type SessionsNote struct {
	ID         int64          `json:"id"`
	At         string         `json:"at"`
	Agent      string         `json:"agent"`
	Session    string         `json:"session"`
	Unverified []string       `json:"unverified"`
	Lines      []SessionsLine `json:"lines"`
}

type SessionsLine struct {
	ID         int64  `json:"id"`
	Text       string `json:"text"`
	Unverified bool   `json:"unverified"`
	// Also son las otras veces que se dijo lo mismo (líneas que se combinaron con esta).
	Also []SessionsOrigin `json:"also"`
}

// SessionsOrigin es una vez que se dijo algo; At vacío si no se sabe cuándo (duplicates.rs Origin).
type SessionsOrigin struct {
	At      string `json:"at"`
	Agent   string `json:"agent"`
	Session string `json:"session"`
}

// SessionsLineEdit es el texto nuevo de una línea; vacío la borra (edit.rs LineEdit).
type SessionsLineEdit struct {
	ID   int64  `json:"id"`
	Text string `json:"text"`
}

func (s *ManagerService) SessionsList(project, filter string, offset, limit int) (SessionsListing, error) {
	var listing SessionsListing
	err := s.memoryJSON(&listing, "sessions-list", "--project", project, "--filter", filter,
		"--offset", fmt.Sprint(offset), "--limit", fmt.Sprint(limit))
	return listing, err
}

func (s *ManagerService) SessionsTopic(id int64) (*SessionsTopicView, error) {
	var view *SessionsTopicView
	err := s.memoryJSON(&view, "sessions-topic", "--id", fmt.Sprint(id))
	return view, err
}

// SessionsForget borra una nota, un tema o todo (kind: note, topic, all).
func (s *ManagerService) SessionsForget(kind, value string) error {
	switch kind {
	case "all":
		return s.memoryJSON(nil, "sessions-forget", "--all")
	case "note", "topic":
		return s.memoryJSON(nil, "sessions-forget", "--"+kind, value)
	}
	return fmt.Errorf(initialLanguage(s.env).text("tipo desconocido %q", "unknown kind %q"), kind)
}

// SessionsForgetProjects borra lo guardado de esos proyectos; los excluidos se vuelven a incluir.
func (s *ManagerService) SessionsForgetProjects(projects []string) error {
	return s.memoryProjects("sessions-forget", projects)
}

// SessionsRenameTopic corrige el título de un tema. Las reglas (vacío, largo) son del núcleo.
// El título va pegado a su opción: uno que empieza con «-» no se confunde con otra opción.
func (s *ManagerService) SessionsRenameTopic(topic int64, title string) error {
	return s.sessionsEdit("--topic", fmt.Sprint(topic), "--title="+title)
}

// SessionsEditNote corrige las líneas de una nota y el núcleo recalcula sus vectores.
func (s *ManagerService) SessionsEditNote(note int64, lines []SessionsLineEdit) error {
	data, err := json.Marshal(lines)
	if err != nil {
		return err
	}
	return s.sessionsEdit("--note", fmt.Sprint(note), "--lines", string(data))
}

// sessionsEdit corre la corrección y avisa si el tema o la nota ya no existen (otra ventana o
// una corrida los borró entre la vista y el guardado): sin esto la ventana diría «guardado».
func (s *ManagerService) sessionsEdit(args ...string) error {
	var reply struct {
		Edited bool `json:"edited"`
	}
	if err := s.memoryJSON(&reply, append([]string{"sessions-edit"}, args...)...); err != nil {
		return err
	}
	if !reply.Edited {
		return errors.New(initialLanguage(s.env).text("el tema o la nota ya no existe", "the topic or note no longer exists"))
	}
	return nil
}

// SessionsExclude excluye esos proyectos (borra lo guardado y no guarda más) o los vuelve a incluir.
func (s *ManagerService) SessionsExclude(projects []string, excluded bool) error {
	return s.memoryProjects("sessions-exclude", projects, undoUnless(excluded)...)
}
