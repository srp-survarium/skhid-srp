package survarium.buttons
{
   import flash.display.MovieClip;
   import flash.text.TextField;
   import flash.text.TextFormat;

   public class ButtonFriends extends ButtonClick
   {

      public var textFieldInvites:TextField;

      public var invites_back:MovieClip;

      protected var _invites:uint = 0;

      public function ButtonFriends()
      {
         super();
      }

      public function set invites(value:uint) : void
      {
         this._invites = value;
         invalidateData();
      }

      override protected function updateText() : void
      {
         super.updateText();
         if(textField) textField.setTextFormat(new TextFormat("Calibri",17,null,true));
         if(this._invites != 0)
         {
            this.invites_back.visible = true;
            if(this.textFieldInvites.text != "(" + this._invites.toString() + ")")
            {
               this.textFieldInvites.text = "(" + this._invites.toString() + ")";
            }
         }
         else
         {
            this.invites_back.visible = false;
            if(this.textFieldInvites.text != "")
            {
               this.textFieldInvites.text = "";
            }
         }
         trace("BF:updated",width,"invites::",this._invites);
      }
   }
}
