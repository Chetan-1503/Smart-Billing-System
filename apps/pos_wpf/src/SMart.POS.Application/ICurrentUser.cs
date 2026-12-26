namespace SMart.POS.Application;

/// <summary>Who is signed in at this counter.</summary>
public interface ICurrentUser
{
    Guid UserId { get; }
}
