package main

import "fmt"

func main() {
	counts := map[string]int{}
	seed := 42
	for i := 0; i < 500000; i++ {
		seed = (seed*1103515245 + 12345) % 2147483648
		counts[fmt.Sprintf("w%d", seed%5000)]++
	}
	total := 0
	for _, n := range counts {
		total += n
	}
	fmt.Println(len(counts), total)
}
