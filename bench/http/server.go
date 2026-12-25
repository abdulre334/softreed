package main

import (
	"encoding/json"
	"net/http"
)

func main() {
	http.HandleFunc("GET /items/{id}", func(w http.ResponseWriter, r *http.Request) {
		w.Header().Set("Content-Type", "application/json")
		json.NewEncoder(w).Encode(map[string]string{"id": r.PathValue("id"), "name": "Tea"})
	})
	http.ListenAndServe("127.0.0.1:8102", nil)
}
