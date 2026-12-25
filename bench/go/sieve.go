package main

import "fmt"

func sieve(n int) int {
	prime := make([]bool, n+1)
	for i := range prime {
		prime[i] = true
	}
	count := 0
	for i := 2; i <= n; i++ {
		if prime[i] {
			count++
			for j := i * i; j <= n; j += i {
				prime[j] = false
			}
		}
	}
	return count
}

func main() { fmt.Println(sieve(3000000)) }
