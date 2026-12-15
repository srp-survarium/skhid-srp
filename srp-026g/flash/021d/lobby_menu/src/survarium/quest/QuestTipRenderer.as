package survarium.quest
{
   import flash.display.Sprite;
   import scaleform.clik.controls.TipRenderer;
   import scaleform.clik.data.DataProvider;
   import survarium.controls.ButtonBarDynam;
   
   public class QuestTipRenderer extends TipRenderer
   {
      
      public var taskList:ButtonBarDynam;
      
      public var background:Sprite;
      
      public function QuestTipRenderer()
      {
         super();
      }
      
      override protected function invalidateData() : void
      {
         if(_data)
         {
            this.taskList.dataProvider = new DataProvider(_data.tasks);
            this.taskList.validateNow();
            this.background.width = this.taskList.width + this.taskList.x;
            this.background.height = this.taskList.height + this.taskList.y;
         }
      }
   }
}

