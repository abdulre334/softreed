package main

import (
	"fmt"
	"strconv"
	"strings"
)

func main() {
	lines := []string{}
	for i := 0; i < 200000; i++ {
		lines = append(lines, fmt.Sprintf("user%d, Item Number %d, %d", i%1000, i, i*7))
	}
	text := strings.Join(lines, "\n")
	total, seen := 0, 0
	for _, line := range strings.Split(text, "\n") {
		cells := strings.Split(line, ", ")
		n, err := strconv.Atoi(cells[2])
		if err != nil {
			panic(err)
		}
		total += n
		if strings.Contains(strings.ReplaceAll(strings.ToLower(cells[1]), "item", "thing"), "thing number 1") {
			seen++
		}
	}
	fmt.Println(total, seen)
}
