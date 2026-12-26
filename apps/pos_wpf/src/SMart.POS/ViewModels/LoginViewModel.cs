using System.Windows.Input;
using SMart.POS.Infrastructure;

namespace SMart.POS.ViewModels;

public sealed class LoginViewModel : ViewModelBase
{
    private readonly AuthService _auth;
    private readonly Action _onSuccess;

    private string _username = string.Empty;
    private string _password = string.Empty;
    private string _message = string.Empty;
    private bool _isBusy;

    public LoginViewModel(AuthService auth, Action onSuccess)
    {
        _auth = auth;
        _onSuccess = onSuccess;
        LoginCommand = new RelayCommand(LoginAsync, () => !IsBusy);
    }

    public string Username
    {
        get => _username;
        set { if (SetProperty(ref _username, value)) _ = RefreshCommands(); }
    }

    public string Password
    {
        get => _password;
        set { if (SetProperty(ref _password, value)) _ = RefreshCommands(); }
    }

    public string Message
    {
        get => _message;
        set => SetProperty(ref _message, value);
    }

    public bool IsBusy
    {
        get => _isBusy;
        set
        {
            if (SetProperty(ref _isBusy, value))
            {
                _ = RefreshCommands();
            }
        }
    }

    public ICommand LoginCommand { get; }

    private async Task LoginAsync()
    {
        if (string.IsNullOrWhiteSpace(Username) || string.IsNullOrEmpty(Password))
        {
            Message = "Enter username and password.";
            return;
        }

        IsBusy = true;
        Message = "Signing in...";

        try
        {
            var ok = await _auth.LoginAsync(Username, Password);
            if (ok)
            {
                Message = string.Empty;
                _onSuccess();
            }
            else
            {
                Message = "Wrong username or password (or no connection on a first sign-in).";
            }
        }
        catch (Exception ex)
        {
            Message = $"Login failed. {ex.Message}";
        }
        finally
        {
            IsBusy = false;
        }
    }

    private Task RefreshCommands()
    {
        (LoginCommand as RelayCommand)?.RaiseCanExecuteChanged();
        return Task.CompletedTask;
    }
}
