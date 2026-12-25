package main

import "fmt"

func count(from, to int) int {
	n := 0
	for i := from; i < to; i++ {
		x, steps := i, 0
		for x > 1 {
			if x%2 == 0 {
				x /= 2
			} else {
				x = 3*x + 1
			}
			steps++
		}
		n += steps
	}
	return n
}

func main() {
	c := make(chan int)
	for i := 0; i < 8; i++ {
		go func() { c <- count(1+i*12500, 1+(i+1)*12500) }()
	}
	total := 0
	for i := 0; i < 8; i++ {
		total += <-c
	}
	fmt.Println(total)
}
