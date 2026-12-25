package main

import (
	"encoding/json"
	"fmt"
)

func main() {
	items := []any{}
	for i := 0; i < 100000; i++ {
		items = append(items, map[string]any{"id": i, "name": fmt.Sprintf("item \"%d\"", i), "price": float64(i) / 4, "tags": []string{"a", "b"}})
	}
	text, _ := json.Marshal(items)
	var back []map[string]any
	if err := json.Unmarshal(text, &back); err != nil {
		panic(err)
	}
	sum := 0
	for _, x := range back {
		sum += int(x["id"].(float64))
	}
	fmt.Println(len(back), sum)
}
