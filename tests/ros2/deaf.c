#include <pthread.h>
#include <signal.h>

void hear_nothing(void) {
    sigset_t all;
    sigfillset(&all);
    pthread_sigmask(SIG_BLOCK, &all, NULL);
}
