// Asks a server as fast as it can: go run load.go ADDRESS REQUESTS CLIENTS [keep]
// Without `keep` every request opens a new connection, as SoftReed needs it.
package main

import (
	"fmt"
	"io"
	"net/http"
	"os"
	"sort"
	"strconv"
	"sync"
	"time"
)

func main() {
	n, _ := strconv.Atoi(os.Args[2])
	c, _ := strconv.Atoi(os.Args[3])
	client := &http.Client{Transport: &http.Transport{DisableKeepAlives: len(os.Args) < 5, MaxIdleConnsPerHost: c}}
	work := make(chan int)
	var wg sync.WaitGroup
	var m sync.Mutex
	var times []float64
	bad := 0
	start := time.Now()
	for i := 0; i < c; i++ {
		wg.Add(1)
		go func() {
			defer wg.Done()
			for range work {
				t := time.Now()
				r, err := client.Get(os.Args[1])
				good := err == nil && r.StatusCode == 200
				if err == nil {
					io.Copy(io.Discard, r.Body)
					r.Body.Close()
				}
				m.Lock()
				times = append(times, time.Since(t).Seconds()*1000)
				if !good {
					bad++
				}
				m.Unlock()
			}
		}()
	}
	for i := 0; i < n; i++ {
		work <- i
	}
	close(work)
	wg.Wait()
	sort.Float64s(times)
	fmt.Printf("%.0f requests/s, median %.1f ms, 99%% below %.1f ms, %d failed\n", float64(n)/time.Since(start).Seconds(), times[n/2], times[n*99/100], bad)
}
