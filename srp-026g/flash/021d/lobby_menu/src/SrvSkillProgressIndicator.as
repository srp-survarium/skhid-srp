package
{
   import survarium.char.SkillProgressIndicator;

   public dynamic class SrvSkillProgressIndicator extends SkillProgressIndicator
   {
      override protected function updatePosition() : void
      {
         for (var i:int = 0; i < _renderers.length; i++)
         {
            var pip:SkillProgressIcon = _renderers[i];
            pip.x = (i - _renderers.length / 2) * 16 + 1;
            pip.y = 0;
            pip.mc_value.visible = i < _value;
         }
      }
   }
}
