package survarium.buttons
{
   import scaleform.clik.controls.Button;
   import survarium.constants.Colors;
   import survarium.constants.TeamSide;
   
   public class PlayerViewButton extends Button
   {
      
      public var btnFirstView:Button;
      
      public var btnThirdView:Button;
      
      public function PlayerViewButton()
      {
         super();
      }
      
      override protected function configUI() : void
      {
         super.configUI();
         preventAutosizing = true;
         mouseChildren = true;
      }
      
      // The bar gives a button its row anew with each list. Its label, the row as text, is the same for every row, so
      // by itself the button would go on writing the name and colour that it wrote before.
      override public function set data(value:Object) : void
      {
         super.data = value;
         invalidateData();
      }
      
      override protected function updateText() : void
      {
         if(_data)
         {
            textField.textColor = _data.team == TeamSide.ENEMY ? Colors.ENEMY : Colors.OTHER_PLAYER;
            textField.text = _data.name;
         }
      }
   }
}

